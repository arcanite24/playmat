//! Complete forward pass for `TxV2` (Phase 7: Grand Artificer v1, Astral Wyrm v1), `TxV3` (Phase 8: v2),
//! and `RelTx` (Phase 5/6: Sparkthopter v1, Spellweaver v1, Riftmage v1) from `.pmweb` bundles.

use crate::format::{ParsedPmWeb, Tensor};
use crate::kernels::{
    dot_f32, gelu_tanh, hl_gauss_to_logit, layernorm_rows, multi_head_attn_qk, rmsnorm_rows, sigmoid, silu,
    swiglu_split, QLinear, QuantScratch,
};
use serde::Deserialize;
use std::collections::HashMap;

pub const NUM_REL_TYPES: usize = 4;

/// A single observation sample passed into `PmWebModel::eval_sample` / `eval_batch`.
#[derive(Clone, Debug)]
pub struct SampleInput<'a> {
    pub glob: &'a [f32],
    /// Entity card bucket ids (`len == n_ent`).
    pub ent_ids: &'a [u32],
    /// Flattened entity features `[n_ent * ent_stride]`.
    pub ents: &'a [f32],
    pub ent_stride: usize,
    /// Optional flattened entity relation target indices `[n_ent * rel_k]` (`< 0` = none).
    pub ent_rel_idx: &'a [i32],
    /// Optional flattened entity relation types `[n_ent * rel_k]` (`1..=4`, `0` = none).
    pub ent_rel_type: &'a [i32],
    pub rel_k: usize,
    /// Action card bucket ids (`len == n_act`).
    pub act_ids: &'a [u32],
    /// Flattened action features `[n_act * act_stride]`.
    pub acts: &'a [f32],
    pub act_stride: usize,
    /// Optional entity index for each action (`len == n_act`, `< 0` = none).
    pub act_ent_idx: &'a [i32],
}

/// Model evaluation outputs for a single sample (matches `playmat_ai::net::Eval` and `infer_server.py`).
#[derive(Clone, Debug)]
pub struct SampleOutput {
    pub logits: Vec<f32>,
    pub value_logit: f32,
    pub threat: Vec<f32>,
    pub act_q: Vec<f32>,
    pub trunk_h: Vec<f32>,
}

/// Reusable scratch buffers so repeated MCTS leaf evaluations perform zero intermediate heap allocations.
#[derive(Default, Debug)]
pub struct Workspace {
    pub q: QuantScratch,
    pub x: Vec<f32>,
    pub x_norm: Vec<f32>,
    pub qkv: Vec<f32>,
    pub q_buf: Vec<f32>,
    pub k_buf: Vec<f32>,
    pub v_buf: Vec<f32>,
    pub attn_out: Vec<f32>,
    pub proj_out: Vec<f32>,
    pub ffn_mid: Vec<f32>,
    pub ffn_act: Vec<f32>,
    pub scores: Vec<f32>,
    pub qn: Vec<f32>,
    pub kn: Vec<f32>,
    pub bias: Vec<f32>,
    pub bias_late: Vec<f32>,
    pub act_bias: Vec<f32>,
    pub ent_in_buf: Vec<f32>,
    pub act_in_buf: Vec<f32>,
    pub act_state: Vec<f32>,
    pub act_norm: Vec<f32>,
    pub pool_kv: Vec<f32>,
    pub pool_out: Vec<f32>,
    pub vfeat: Vec<f32>,
    pub trunk_ln_out: Vec<f32>,
    pub trunk_h: Vec<f32>,
    pub val_h: Vec<f32>,
    pub val_raw: Vec<f32>,
    pub pol_q: Vec<f32>,
    pub pol_k: Vec<f32>,
    pub abias_mid: Vec<f32>,
    pub emb_row: Vec<f32>,
    pub mask_t: Vec<bool>,
    pub mask_a: Vec<bool>,
}

fn take_tensor(map: &mut HashMap<String, Tensor>, name: &str) -> Result<Tensor, String> {
    map.remove(name).ok_or_else(|| format!("missing tensor {name:?}"))
}

fn take_f32(map: &mut HashMap<String, Tensor>, name: &str) -> Result<Vec<f32>, String> {
    let t = take_tensor(map, name)?;
    Ok(t.as_f32()?.to_vec())
}

fn take_linear(map: &mut HashMap<String, Tensor>, prefix: &str, has_bias: bool) -> Result<QLinear, String> {
    let w = take_tensor(map, &format!("{prefix}.weight"))?;
    let b = if has_bias { Some(take_f32(map, &format!("{prefix}.bias"))?) } else { None };
    QLinear::new(w, b)
}

fn fit_slice(src: &[f32], target_len: usize, dst: &mut [f32]) {
    let n = src.len().min(target_len);
    dst[..n].copy_from_slice(&src[..n]);
    if n < target_len {
        dst[n..target_len].fill(0.0);
    }
}

#[derive(Clone, Debug)]
struct SwiGluBlock {
    w12: QLinear,
    w3: QLinear,
    ff: usize,
}

impl SwiGluBlock {
    fn load(map: &mut HashMap<String, Tensor>, prefix: &str, ff: usize) -> Result<Self, String> {
        let w12 = take_linear(map, &format!("{prefix}.w12"), false)?;
        let w3 = take_linear(map, &format!("{prefix}.w3"), false)?;
        Ok(Self { w12, w3, ff })
    }

    #[allow(clippy::too_many_arguments)]
    fn forward_add(
        &self,
        x_norm: &[f32],
        rows: usize,
        residual: &mut [f32],
        ffn_mid: &mut Vec<f32>,
        ffn_act: &mut Vec<f32>,
        proj_out: &mut Vec<f32>,
        q: &mut QuantScratch,
    ) {
        let d = self.w3.out_dim;
        ffn_mid.resize(rows * 2 * self.ff, 0.0);
        ffn_act.resize(rows * self.ff, 0.0);
        proj_out.resize(rows * d, 0.0);
        self.w12.forward_rows(x_norm, rows, ffn_mid, q);
        swiglu_split(ffn_mid, rows, self.ff, ffn_act);
        self.w3.forward_rows(ffn_act, rows, proj_out, q);
        for i in 0..rows * d {
            residual[i] += proj_out[i];
        }
    }
}

#[derive(Clone, Debug)]
struct TxV2EncBlock {
    ln1: Vec<f32>,
    qkv: QLinear,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
    out: QLinear,
    ln2: Vec<f32>,
    ffn: SwiGluBlock,
}

#[derive(Clone, Debug)]
struct TxV2ActBlock {
    ln_x: Vec<f32>,
    x_q: QLinear,
    x_kv: QLinear,
    x_q_norm: Vec<f32>,
    x_k_norm: Vec<f32>,
    x_out: QLinear,
    ln_s: Vec<f32>,
    s_qkv: QLinear,
    s_q_norm: Vec<f32>,
    s_k_norm: Vec<f32>,
    s_out: QLinear,
    ln_ff: Vec<f32>,
    ffn: SwiGluBlock,
}

#[derive(Clone, Debug, Deserialize)]
struct TxV2Cfg {
    d: usize,
    heads: usize,
    layers: usize,
    ff: usize,
    buckets: usize,
    d_card: usize,
    act_layers: usize,
    pool_queries: usize,
    val_bins: usize,
    ent_f: usize,
    act_f: usize,
    glob_f: usize,
    #[serde(default = "default_one")]
    rel: usize,
    #[serde(default = "default_rel_k")]
    rel_k: usize,
    #[serde(default = "default_one")]
    act_ent: usize,
    #[serde(default)]
    dueling_act_q: usize,
    #[serde(default)]
    threat_dim: Option<usize>,
}

fn default_one() -> usize {
    1
}
fn default_rel_k() -> usize {
    3
}

/// Unified Phase 7 (`TxV2`) and Phase 8 (`TxV3`) Relational Transformer.
#[derive(Clone, Debug)]
pub struct TxV23Model {
    pub is_v3: bool,
    pub d: usize,
    pub heads: usize,
    pub head_dim: usize,
    pub buckets: usize,
    pub d_card: usize,
    pub ent_f: usize,
    pub act_f: usize,
    pub glob_f: usize,
    pub rel_k: usize,
    pub use_rel: bool,
    pub act_ent: bool,
    pub pool_queries: usize,
    pub val_bins: usize,
    pub dueling_act_q: bool,
    pub threat_dim: usize,

    emb: Tensor,
    ent_in: QLinear,
    glob_in: QLinear,
    /// TxV2 shared rel_bias `[2*NUM_REL_TYPES, heads]`
    rel_bias_v2: Option<Vec<f32>>,
    /// TxV3 stage-averaged biases (`early`, `late`)
    rel_bias_early: Option<Vec<f32>>,
    rel_bias_late: Option<Vec<f32>>,
    stack_bias_early: Option<Vec<f32>>,
    stack_bias_late: Option<Vec<f32>>,
    /// TxV3 averaged `act_rel_bias [6, heads]`
    act_rel_bias_shared: Option<Vec<f32>>,

    blocks: Vec<TxV2EncBlock>,
    ln_f: Vec<f32>,

    pool_q: Vec<f32>,
    pool_scale: Option<Vec<f32>>,
    pool_kv: QLinear,
    pool_q_norm: Vec<f32>,
    pool_k_norm: Vec<f32>,

    trunk_ln: Vec<f32>,
    trunk1: QLinear,
    trunk_ffn_ln: Option<Vec<f32>>,
    trunk_ffn: Option<SwiGluBlock>,

    val_ln: Vec<f32>,
    val_fc1: QLinear,
    val_ffn_ln: Option<Vec<f32>>,
    val_ffn: Option<SwiGluBlock>,
    val_fc2: QLinear,

    belief: QLinear,
    belief_bias: f32,
    threat: QLinear,

    act_in: QLinear,
    act_blocks: Vec<TxV2ActBlock>,
    act_ln_f: Vec<f32>,
    query: QLinear,
    pol_q_ln: Vec<f32>,
    pol_k_ln: Vec<f32>,
    abias_0: QLinear,
    abias_2: QLinear,
    act_q_head: QLinear,
}

impl TxV23Model {
    pub fn from_parsed(mut parsed: ParsedPmWeb, is_v3: bool) -> Result<Self, String> {
        let cfg: TxV2Cfg =
            serde_json::from_value(parsed.header.cfg.clone()).map_err(|e| format!("bad txv2/txv3 cfg: {e}"))?;
        let head_dim = cfg.d / cfg.heads;
        let map = &mut parsed.tensors;

        let emb = take_tensor(map, "emb.emb_id")?;
        let ent_in = take_linear(map, "ent_in", true)?;
        let glob_in = take_linear(map, "glob_in", true)?;

        let rel_bias_v2 = if !is_v3 && cfg.rel != 0 {
            map.remove("rel_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()))
        } else {
            None
        };
        let rel_bias_early = map.remove("v3.early.rel_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));
        let rel_bias_late = map.remove("v3.late.rel_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));
        let stack_bias_early = map.remove("v3.early.stack_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));
        let stack_bias_late = map.remove("v3.late.stack_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));

        let mut blocks = Vec::with_capacity(cfg.layers);
        for i in 0..cfg.layers {
            let p = format!("blocks.{i}");
            blocks.push(TxV2EncBlock {
                ln1: take_f32(map, &format!("{p}.ln1.weight"))?,
                qkv: take_linear(map, &format!("{p}.qkv"), false)?,
                q_norm: take_f32(map, &format!("{p}.q_norm.weight"))?,
                k_norm: take_f32(map, &format!("{p}.k_norm.weight"))?,
                out: take_linear(map, &format!("{p}.out"), false)?,
                ln2: take_f32(map, &format!("{p}.ln2.weight"))?,
                ffn: SwiGluBlock::load(map, &format!("{p}.ffn"), cfg.ff)?,
            });
        }
        let ln_f = take_f32(map, "ln_f.weight")?;

        let pool_q = take_f32(map, "pool_q")?;
        let pool_scale = map.remove("pool_scale").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));
        let pool_kv = take_linear(map, "pool_kv", false)?;
        let pool_q_norm = take_f32(map, "pool_q_norm.weight")?;
        let pool_k_norm = take_f32(map, "pool_k_norm.weight")?;

        let trunk_ln = take_f32(map, "trunk_ln.weight")?;
        let trunk1 = take_linear(map, "trunk1", true)?;
        let (trunk_ffn_ln, trunk_ffn) = if is_v3 {
            (Some(take_f32(map, "trunk_ffn_ln.weight")?), Some(SwiGluBlock::load(map, "trunk_ffn", 2 * cfg.d)?))
        } else {
            (None, None)
        };

        let val_ln = take_f32(map, "val_ln.weight")?;
        let val_fc1 = take_linear(map, "val_fc1", true)?;
        let (val_ffn_ln, val_ffn) = if is_v3 {
            (Some(take_f32(map, "val_ffn_ln.weight")?), Some(SwiGluBlock::load(map, "val_ffn", 2 * cfg.d)?))
        } else {
            (None, None)
        };
        let val_fc2 = take_linear(map, "val_fc2", true)?;

        let belief = take_linear(map, "belief", true)?;
        let belief_bias =
            map.remove("belief_bias").and_then(|t| t.as_f32().ok().and_then(|s| s.first().copied())).unwrap_or(-2.725);
        let threat = take_linear(map, "threat", true)?;
        let threat_dim = cfg.threat_dim.unwrap_or(threat.out_dim);

        let act_in = take_linear(map, "act_in", true)?;
        let mut act_blocks = Vec::with_capacity(cfg.act_layers);
        let mut arb_sum: Option<Vec<f32>> = None;
        for i in 0..cfg.act_layers {
            let p = format!("act_blocks.{i}");
            if is_v3 {
                if let Ok(arb) = take_f32(map, &format!("{p}.act_rel_bias")) {
                    match &mut arb_sum {
                        Some(acc) => {
                            for (a, &v) in acc.iter_mut().zip(arb.iter()) {
                                *a += v;
                            }
                        }
                        None => arb_sum = Some(arb),
                    }
                }
            }
            act_blocks.push(TxV2ActBlock {
                ln_x: take_f32(map, &format!("{p}.ln_x.weight"))?,
                x_q: take_linear(map, &format!("{p}.x_q"), false)?,
                x_kv: take_linear(map, &format!("{p}.x_kv"), false)?,
                x_q_norm: take_f32(map, &format!("{p}.x_q_norm.weight"))?,
                x_k_norm: take_f32(map, &format!("{p}.x_k_norm.weight"))?,
                x_out: take_linear(map, &format!("{p}.x_out"), false)?,
                ln_s: take_f32(map, &format!("{p}.ln_s.weight"))?,
                s_qkv: take_linear(map, &format!("{p}.s_qkv"), false)?,
                s_q_norm: take_f32(map, &format!("{p}.s_q_norm.weight"))?,
                s_k_norm: take_f32(map, &format!("{p}.s_k_norm.weight"))?,
                s_out: take_linear(map, &format!("{p}.s_out"), false)?,
                ln_ff: take_f32(map, &format!("{p}.ln_ff.weight"))?,
                ffn: SwiGluBlock::load(map, &format!("{p}.ffn"), 2 * cfg.d)?,
            });
        }
        let act_rel_bias_shared = arb_sum.map(|mut acc| {
            let inv = 1.0 / (cfg.act_layers.max(1) as f32);
            for v in &mut acc {
                *v *= inv;
            }
            acc
        });

        let act_ln_f = take_f32(map, "act_ln_f.weight")?;
        let query = take_linear(map, "query", true)?;
        let pol_q_ln = take_f32(map, "pol_q_ln.weight")?;
        let pol_k_ln = take_f32(map, "pol_k_ln.weight")?;
        let abias_0 = take_linear(map, "abias.0", true)?;
        let abias_2 = take_linear(map, "abias.2", true)?;
        let act_q_head = take_linear(map, "act_q_head", true)?;

        Ok(Self {
            is_v3,
            d: cfg.d,
            heads: cfg.heads,
            head_dim,
            buckets: cfg.buckets,
            d_card: cfg.d_card,
            ent_f: cfg.ent_f,
            act_f: cfg.act_f,
            glob_f: cfg.glob_f,
            rel_k: cfg.rel_k,
            use_rel: cfg.rel != 0,
            act_ent: cfg.act_ent != 0,
            pool_queries: cfg.pool_queries,
            val_bins: cfg.val_bins,
            dueling_act_q: cfg.dueling_act_q != 0,
            threat_dim,
            emb,
            ent_in,
            glob_in,
            rel_bias_v2,
            rel_bias_early,
            rel_bias_late,
            stack_bias_early,
            stack_bias_late,
            act_rel_bias_shared,
            blocks,
            ln_f,
            pool_q,
            pool_scale,
            pool_kv,
            pool_q_norm,
            pool_k_norm,
            trunk_ln,
            trunk1,
            trunk_ffn_ln,
            trunk_ffn,
            val_ln,
            val_fc1,
            val_ffn_ln,
            val_ffn,
            val_fc2,
            belief,
            belief_bias,
            threat,
            act_in,
            act_blocks,
            act_ln_f,
            query,
            pol_q_ln,
            pol_k_ln,
            abias_0,
            abias_2,
            act_q_head,
        })
    }

    fn build_enc_bias(
        &self,
        sample: &SampleInput<'_>,
        t_len: usize,
        rel_bias: Option<&[f32]>,
        stack_bias: Option<&[f32]>,
        out: &mut Vec<f32>,
    ) {
        let h = self.heads;
        let ne = sample.ent_ids.len();
        out.resize(h * t_len * t_len, 0.0);
        out.fill(0.0);

        if let Some(rb) = rel_bias {
            if self.use_rel && !sample.ent_rel_idx.is_empty() && !sample.ent_rel_type.is_empty() && sample.rel_k > 0 {
                let k_use = sample.rel_k.min(self.rel_k);
                for ei in 0..ne {
                    for kk in 0..k_use {
                        let off = ei * sample.rel_k + kk;
                        let (Some(&ri), Some(&rt)) = (sample.ent_rel_idx.get(off), sample.ent_rel_type.get(off)) else {
                            continue;
                        };
                        if rt >= 1 && (rt as usize) <= NUM_REL_TYPES && ri >= 0 && (ri as usize) < ne {
                            let r_idx = (rt as usize) - 1;
                            let src = 1 + ei;
                            let dst = 1 + (ri as usize);
                            for hi in 0..h {
                                out[(hi * t_len + src) * t_len + dst] += rb[r_idx * h + hi];
                                out[(hi * t_len + dst) * t_len + src] += rb[(NUM_REL_TYPES + r_idx) * h + hi];
                            }
                        }
                    }
                }
            }
        }

        if let Some(sb) = stack_bias {
            let mut stk: Vec<(usize, i32)> = Vec::new();
            for ei in 0..ne {
                let feat_base = ei * sample.ent_stride;
                if sample.ent_stride > 3 && sample.ents[feat_base + 3] > 0.5 {
                    let pos = if sample.ent_stride > 56 {
                        let f56 = sample.ents[feat_base + 56].max(0.05);
                        (1.0 / f56 - 1.0).round().clamp(0.0, 16.0) as i32
                    } else {
                        0
                    };
                    stk.push((ei, pos));
                    if stk.len() == 8 {
                        break;
                    }
                }
            }
            for &(ei, pi) in &stk {
                for &(ej, pj) in &stk {
                    let rel_pos = (pi - pj + 4).clamp(0, 8) as usize;
                    let si = 1 + ei;
                    let sj = 1 + ej;
                    for hi in 0..h {
                        out[(hi * t_len + si) * t_len + sj] += sb[rel_pos * h + hi];
                    }
                }
            }
        }
    }

    pub fn eval_sample(&self, sample: &SampleInput<'_>, ws: &mut Workspace) -> SampleOutput {
        let d = self.d;
        let ne = sample.ent_ids.len();
        let na = sample.act_ids.len();
        let t_len = 1 + ne;

        // 1. Global token + entity tokens
        ws.x.resize(t_len * d, 0.0);
        ws.vfeat.resize(self.glob_f, 0.0);
        fit_slice(sample.glob, self.glob_f, &mut ws.vfeat[..self.glob_f]);
        let glob_fitted = ws.vfeat[..self.glob_f].to_vec();
        self.glob_in.forward_rows(&glob_fitted, 1, &mut ws.x[..d], &mut ws.q);

        if ne > 0 {
            let ein_dim = self.d_card + self.ent_f;
            ws.ent_in_buf.resize(ne * ein_dim, 0.0);
            ws.emb_row.resize(self.d_card, 0.0);
            for i in 0..ne {
                let cid = (sample.ent_ids[i] as usize).min(self.buckets.saturating_sub(1));
                self.emb.read_row(cid, &mut ws.emb_row);
                let dst = &mut ws.ent_in_buf[i * ein_dim..(i + 1) * ein_dim];
                dst[..self.d_card].copy_from_slice(&ws.emb_row);
                let ef_src = sample.ents.get(i * sample.ent_stride..(i + 1) * sample.ent_stride).unwrap_or(&[]);
                fit_slice(ef_src, self.ent_f, &mut dst[self.d_card..]);
            }
            self.ent_in.forward_rows(&ws.ent_in_buf, ne, &mut ws.x[d..t_len * d], &mut ws.q);
        }

        // 2. Encoder relational & stack biases
        ws.mask_t.resize(t_len, true);
        ws.mask_t.fill(true);
        let half = (self.blocks.len() / 2).max(1);
        if self.is_v3 {
            self.build_enc_bias(
                sample,
                t_len,
                self.rel_bias_early.as_deref(),
                self.stack_bias_early.as_deref(),
                &mut ws.bias,
            );
            self.build_enc_bias(
                sample,
                t_len,
                self.rel_bias_late.as_deref(),
                self.stack_bias_late.as_deref(),
                &mut ws.bias_late,
            );
        } else if self.rel_bias_v2.is_some() {
            self.build_enc_bias(sample, t_len, self.rel_bias_v2.as_deref(), None, &mut ws.bias);
        }

        // 3. Encoder transformer blocks
        ws.x_norm.resize(t_len * d, 0.0);
        ws.qkv.resize(t_len * 3 * d, 0.0);
        ws.q_buf.resize(t_len * d, 0.0);
        ws.k_buf.resize(t_len * d, 0.0);
        ws.v_buf.resize(t_len * d, 0.0);
        ws.attn_out.resize(t_len * d, 0.0);
        ws.proj_out.resize(t_len * d, 0.0);

        for (li, blk) in self.blocks.iter().enumerate() {
            rmsnorm_rows(&ws.x, &blk.ln1, t_len, d, &mut ws.x_norm);
            blk.qkv.forward_rows(&ws.x_norm, t_len, &mut ws.qkv, &mut ws.q);
            for ti in 0..t_len {
                let src = &ws.qkv[ti * 3 * d..(ti + 1) * 3 * d];
                ws.q_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[0..d]);
                ws.k_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[d..2 * d]);
                ws.v_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[2 * d..3 * d]);
            }
            let bias_opt = if self.is_v3 {
                Some(if li < half { ws.bias.as_slice() } else { ws.bias_late.as_slice() })
            } else if self.rel_bias_v2.is_some() {
                Some(ws.bias.as_slice())
            } else {
                None
            };
            multi_head_attn_qk(
                &ws.q_buf,
                &ws.k_buf,
                &ws.v_buf,
                &blk.q_norm,
                &blk.k_norm,
                t_len,
                t_len,
                self.heads,
                self.head_dim,
                bias_opt,
                &ws.mask_t,
                &mut ws.attn_out,
                &mut ws.scores,
                &mut ws.qn,
                &mut ws.kn,
            );
            blk.out.forward_rows(&ws.attn_out, t_len, &mut ws.proj_out, &mut ws.q);
            for i in 0..t_len * d {
                ws.x[i] += ws.proj_out[i];
            }
            rmsnorm_rows(&ws.x, &blk.ln2, t_len, d, &mut ws.x_norm);
            blk.ffn.forward_add(
                &ws.x_norm,
                t_len,
                &mut ws.x,
                &mut ws.ffn_mid,
                &mut ws.ffn_act,
                &mut ws.proj_out,
                &mut ws.q,
            );
        }
        rmsnorm_rows(&ws.x, &self.ln_f, t_len, d, &mut ws.x_norm);
        // `tokens` now lives in `ws.x`
        ws.x.copy_from_slice(&ws.x_norm);

        // 4. Multi-query attention pooling -> trunk `h` + value head
        ws.pool_kv.resize(t_len * 2 * d, 0.0);
        self.pool_kv.forward_rows(&ws.x, t_len, &mut ws.pool_kv, &mut ws.q);
        for ti in 0..t_len {
            let src = &ws.pool_kv[ti * 2 * d..(ti + 1) * 2 * d];
            ws.k_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[0..d]);
            ws.v_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[d..2 * d]);
        }
        ws.pool_out.resize(self.pool_queries * d, 0.0);
        multi_head_attn_qk(
            &self.pool_q,
            &ws.k_buf,
            &ws.v_buf,
            &self.pool_q_norm,
            &self.pool_k_norm,
            self.pool_queries,
            t_len,
            self.heads,
            self.head_dim,
            None,
            &ws.mask_t,
            &mut ws.pool_out,
            &mut ws.scores,
            &mut ws.qn,
            &mut ws.kn,
        );
        if let Some(ref ps) = self.pool_scale {
            for qi in 0..self.pool_queries {
                let s = ps[qi];
                for j in 0..d {
                    ws.pool_out[qi * d + j] *= s;
                }
            }
        }

        let trunk_in = (1 + self.pool_queries) * d + self.glob_f;
        ws.vfeat.resize(trunk_in, 0.0);
        ws.vfeat[0..d].copy_from_slice(&ws.x[0..d]);
        ws.vfeat[d..(1 + self.pool_queries) * d].copy_from_slice(&ws.pool_out);
        ws.vfeat[(1 + self.pool_queries) * d..trunk_in].copy_from_slice(&glob_fitted);

        // Trunk h
        ws.trunk_ln_out.resize(trunk_in, 0.0);
        ws.trunk_h.resize(d, 0.0);
        rmsnorm_rows(&ws.vfeat, &self.trunk_ln, 1, trunk_in, &mut ws.trunk_ln_out);
        self.trunk1.forward_rows(&ws.trunk_ln_out, 1, &mut ws.trunk_h, &mut ws.q);
        for v in &mut ws.trunk_h {
            *v = silu(*v);
        }
        if let (Some(ref ln), Some(ref ffn)) = (&self.trunk_ffn_ln, &self.trunk_ffn) {
            ws.pol_q.resize(d, 0.0);
            rmsnorm_rows(&ws.trunk_h, ln, 1, d, &mut ws.pol_q);
            ffn.forward_add(
                &ws.pol_q,
                1,
                &mut ws.trunk_h,
                &mut ws.ffn_mid,
                &mut ws.ffn_act,
                &mut ws.proj_out,
                &mut ws.q,
            );
        }

        // Value head
        ws.val_h.resize(d, 0.0);
        rmsnorm_rows(&ws.vfeat, &self.val_ln, 1, trunk_in, &mut ws.trunk_ln_out);
        self.val_fc1.forward_rows(&ws.trunk_ln_out, 1, &mut ws.val_h, &mut ws.q);
        for v in &mut ws.val_h {
            *v = silu(*v);
        }
        if let (Some(ref ln), Some(ref ffn)) = (&self.val_ffn_ln, &self.val_ffn) {
            ws.pol_q.resize(d, 0.0);
            rmsnorm_rows(&ws.val_h, ln, 1, d, &mut ws.pol_q);
            ffn.forward_add(&ws.pol_q, 1, &mut ws.val_h, &mut ws.ffn_mid, &mut ws.ffn_act, &mut ws.proj_out, &mut ws.q);
        }
        ws.val_raw.resize(self.val_bins, 0.0);
        self.val_fc2.forward_rows(&ws.val_h, 1, &mut ws.val_raw, &mut ws.q);
        let value_logit = hl_gauss_to_logit(&ws.val_raw);

        // Threat head
        let mut threat = vec![0.0f32; self.threat_dim];
        self.threat.forward_rows(&ws.trunk_h, 1, &mut threat, &mut ws.q);

        // 5. Comparative Action Decoder
        if na == 0 {
            return SampleOutput {
                logits: Vec::new(),
                value_logit,
                threat,
                act_q: Vec::new(),
                trunk_h: ws.trunk_h.clone(),
            };
        }

        let ain_dim = self.d_card + self.act_f + if self.act_ent { d } else { 0 };
        ws.act_in_buf.resize(na * ain_dim, 0.0);
        ws.emb_row.resize(self.d_card, 0.0);
        for i in 0..na {
            let cid = (sample.act_ids[i] as usize).min(self.buckets.saturating_sub(1));
            self.emb.read_row(cid, &mut ws.emb_row);
            let dst = &mut ws.act_in_buf[i * ain_dim..(i + 1) * ain_dim];
            dst[..self.d_card].copy_from_slice(&ws.emb_row);
            let af_src = sample.acts.get(i * sample.act_stride..(i + 1) * sample.act_stride).unwrap_or(&[]);
            fit_slice(af_src, self.act_f, &mut dst[self.d_card..self.d_card + self.act_f]);
            if self.act_ent {
                let ctx_dst = &mut dst[self.d_card + self.act_f..ain_dim];
                let ae = sample.act_ent_idx.get(i).copied().unwrap_or(-1);
                if ae >= 0 && (ae as usize) < ne {
                    let ti = 1 + (ae as usize);
                    ctx_dst.copy_from_slice(&ws.x[ti * d..(ti + 1) * d]);
                } else {
                    ctx_dst.fill(0.0);
                }
            }
        }
        ws.act_state.resize(na * d, 0.0);
        self.act_in.forward_rows(&ws.act_in_buf, na, &mut ws.act_state, &mut ws.q);

        // Build TxV3 2-hop action-to-entity cross-attention bias if present
        let has_act_bias = self.act_rel_bias_shared.is_some();
        if let Some(ref arb) = self.act_rel_bias_shared {
            let h = self.heads;
            ws.act_bias.resize(h * na * t_len, 0.0);
            ws.act_bias.fill(0.0);
            for ai in 0..na {
                // type 0 -> global token 0
                for hi in 0..h {
                    ws.act_bias[(hi * na + ai) * t_len] += arb[hi];
                }
                let ae = sample.act_ent_idx.get(ai).copied().unwrap_or(-1);
                if ae >= 0 && (ae as usize) < ne {
                    let ae_u = ae as usize;
                    // type 1 -> self entity
                    for hi in 0..h {
                        ws.act_bias[(hi * na + ai) * t_len + 1 + ae_u] += arb[h + hi];
                    }
                    // type 2..5 -> 1-hop neighbors of self entity
                    if self.use_rel
                        && !sample.ent_rel_idx.is_empty()
                        && !sample.ent_rel_type.is_empty()
                        && sample.rel_k > 0
                    {
                        let k_use = sample.rel_k.min(self.rel_k);
                        for kk in 0..k_use {
                            let off = ae_u * sample.rel_k + kk;
                            let (Some(&ri), Some(&rt)) = (sample.ent_rel_idx.get(off), sample.ent_rel_type.get(off))
                            else {
                                continue;
                            };
                            if rt >= 1 && (rt as usize) <= NUM_REL_TYPES && ri >= 0 && (ri as usize) < ne {
                                let t_nb = 1 + (rt as usize);
                                let dst_t = 1 + (ri as usize);
                                for hi in 0..h {
                                    ws.act_bias[(hi * na + ai) * t_len + dst_t] += arb[t_nb * h + hi];
                                }
                            }
                        }
                    }
                }
            }
        }

        ws.mask_a.resize(na, true);
        ws.mask_a.fill(true);
        ws.act_norm.resize(na * d, 0.0);

        for ab in &self.act_blocks {
            // Cross-attention: actions attend to state tokens
            rmsnorm_rows(&ws.act_state, &ab.ln_x, na, d, &mut ws.act_norm);
            ws.q_buf.resize(na * d, 0.0);
            ab.x_q.forward_rows(&ws.act_norm, na, &mut ws.q_buf, &mut ws.q);
            ws.pool_kv.resize(t_len * 2 * d, 0.0);
            ab.x_kv.forward_rows(&ws.x, t_len, &mut ws.pool_kv, &mut ws.q);
            ws.k_buf.resize(t_len * d, 0.0);
            ws.v_buf.resize(t_len * d, 0.0);
            for ti in 0..t_len {
                let src = &ws.pool_kv[ti * 2 * d..(ti + 1) * 2 * d];
                ws.k_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[0..d]);
                ws.v_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[d..2 * d]);
            }
            ws.attn_out.resize(na * d, 0.0);
            multi_head_attn_qk(
                &ws.q_buf,
                &ws.k_buf,
                &ws.v_buf,
                &ab.x_q_norm,
                &ab.x_k_norm,
                na,
                t_len,
                self.heads,
                self.head_dim,
                if has_act_bias { Some(ws.act_bias.as_slice()) } else { None },
                &ws.mask_t,
                &mut ws.attn_out,
                &mut ws.scores,
                &mut ws.qn,
                &mut ws.kn,
            );
            ws.proj_out.resize(na * d, 0.0);
            ab.x_out.forward_rows(&ws.attn_out, na, &mut ws.proj_out, &mut ws.q);
            for i in 0..na * d {
                ws.act_state[i] += ws.proj_out[i];
            }

            // Candidate-to-candidate self-attention
            rmsnorm_rows(&ws.act_state, &ab.ln_s, na, d, &mut ws.act_norm);
            ws.qkv.resize(na * 3 * d, 0.0);
            ab.s_qkv.forward_rows(&ws.act_norm, na, &mut ws.qkv, &mut ws.q);
            ws.q_buf.resize(na * d, 0.0);
            ws.k_buf.resize(na * d, 0.0);
            ws.v_buf.resize(na * d, 0.0);
            for ai in 0..na {
                let src = &ws.qkv[ai * 3 * d..(ai + 1) * 3 * d];
                ws.q_buf[ai * d..(ai + 1) * d].copy_from_slice(&src[0..d]);
                ws.k_buf[ai * d..(ai + 1) * d].copy_from_slice(&src[d..2 * d]);
                ws.v_buf[ai * d..(ai + 1) * d].copy_from_slice(&src[2 * d..3 * d]);
            }
            multi_head_attn_qk(
                &ws.q_buf,
                &ws.k_buf,
                &ws.v_buf,
                &ab.s_q_norm,
                &ab.s_k_norm,
                na,
                na,
                self.heads,
                self.head_dim,
                None,
                &ws.mask_a,
                &mut ws.attn_out,
                &mut ws.scores,
                &mut ws.qn,
                &mut ws.kn,
            );
            ab.s_out.forward_rows(&ws.attn_out, na, &mut ws.proj_out, &mut ws.q);
            for i in 0..na * d {
                ws.act_state[i] += ws.proj_out[i];
            }

            // SwiGLU FFN
            rmsnorm_rows(&ws.act_state, &ab.ln_ff, na, d, &mut ws.act_norm);
            ab.ffn.forward_add(
                &ws.act_norm,
                na,
                &mut ws.act_state,
                &mut ws.ffn_mid,
                &mut ws.ffn_act,
                &mut ws.proj_out,
                &mut ws.q,
            );
        }

        rmsnorm_rows(&ws.act_state, &self.act_ln_f, na, d, &mut ws.act_norm);

        // Policy logits = dot(pol_q_ln(query(h)), pol_k_ln(a)) / sqrt(d) + abias(a)
        ws.pol_q.resize(d, 0.0);
        ws.proj_out.resize(d, 0.0);
        self.query.forward_rows(&ws.trunk_h, 1, &mut ws.proj_out, &mut ws.q);
        rmsnorm_rows(&ws.proj_out, &self.pol_q_ln, 1, d, &mut ws.pol_q);

        ws.pol_k.resize(na * d, 0.0);
        rmsnorm_rows(&ws.act_norm, &self.pol_k_ln, na, d, &mut ws.pol_k);

        let abias_h = self.abias_0.out_dim;
        ws.abias_mid.resize(na * abias_h, 0.0);
        self.abias_0.forward_rows(&ws.act_norm, na, &mut ws.abias_mid, &mut ws.q);
        for v in &mut ws.abias_mid {
            *v = silu(*v);
        }
        let mut abias_out = vec![0.0f32; na];
        self.abias_2.forward_rows(&ws.abias_mid, na, &mut abias_out, &mut ws.q);

        let inv_sqrt_d = 1.0 / (d as f32).sqrt();
        let mut logits = vec![0.0f32; na];
        for i in 0..na {
            let pk = &ws.pol_k[i * d..(i + 1) * d];
            logits[i] = dot_f32(&ws.pol_q, pk) * inv_sqrt_d + abias_out[i];
        }

        // ActQ head (with optional dueling zero-mean advantage for TxV3)
        let mut adv_raw = vec![0.0f32; na];
        self.act_q_head.forward_rows(&ws.act_norm, na, &mut adv_raw, &mut ws.q);
        let mut act_q = vec![0.5f32; na];
        if self.dueling_act_q {
            let max_l = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let mut sum_e = 0.0f32;
            let mut mean_adv = 0.0f32;
            for i in 0..na {
                let e = (logits[i] - max_l).exp();
                sum_e += e;
                mean_adv += e * adv_raw[i];
            }
            if sum_e > 0.0 {
                mean_adv /= sum_e;
            }
            for i in 0..na {
                act_q[i] = sigmoid(value_logit + (adv_raw[i] - mean_adv));
            }
        } else {
            for i in 0..na {
                act_q[i] = sigmoid(adv_raw[i]);
            }
        }

        SampleOutput { logits, value_logit, threat, act_q, trunk_h: ws.trunk_h.clone() }
    }

    pub fn belief(&self, h: &[f32], card_ids: &[u32], ws: &mut Workspace) -> Vec<f32> {
        let mut q = vec![0.0f32; self.d_card];
        self.belief.forward_rows(h, 1, &mut q, &mut ws.q);
        ws.emb_row.resize(self.d_card, 0.0);
        card_ids
            .iter()
            .map(|&cid| {
                let i = (cid as usize).min(self.buckets - 1);
                self.emb.read_row(i, &mut ws.emb_row);
                dot_f32(&ws.emb_row, &q) + self.belief_bias
            })
            .collect()
    }
}

/// Phase 5/6 `Rel-Tx` (`arch = "tx"`, LayerNorm + GELU/ReLU + ThreatHead) loaded from `.pmweb`.
#[derive(Clone, Debug)]
struct RelTxEncBlock {
    ln1_w: Vec<f32>,
    ln1_b: Vec<f32>,
    qkv: QLinear,
    out: QLinear,
    ln2_w: Vec<f32>,
    ln2_b: Vec<f32>,
    ff1: QLinear,
    ff2: QLinear,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Deserialize)]
struct RelTxCfg {
    d: usize,
    heads: usize,
    layers: usize,
    ff: usize,
    #[serde(default = "default_4k")]
    buckets: usize,
    #[serde(default = "default_dim")]
    dim: usize,
    #[serde(default)]
    gelu: usize,
    #[serde(default)]
    val_mlp: usize,
    #[serde(default)]
    rel: usize,
    #[serde(default = "default_one")]
    rel_k: usize,
    #[serde(default)]
    act_ent: usize,
    #[serde(default)]
    ent_f: Option<usize>,
    #[serde(default)]
    act_f: Option<usize>,
    #[serde(default)]
    glob_f: Option<usize>,
}

fn default_4k() -> usize {
    4096
}
fn default_dim() -> usize {
    32
}

#[derive(Clone, Debug)]
pub struct RelTxModel {
    pub d: usize,
    pub heads: usize,
    pub head_dim: usize,
    pub buckets: usize,
    pub dim: usize,
    pub gelu: bool,
    pub use_rel: bool,
    pub rel_k: usize,
    pub act_ent: bool,
    pub ent_f: usize,
    pub act_f: usize,
    pub glob_f: usize,
    emb: Tensor,
    ent_in: QLinear,
    glob_in: QLinear,
    rel_bias: Option<Vec<f32>>,
    blocks: Vec<RelTxEncBlock>,
    ln_f_w: Vec<f32>,
    ln_f_b: Vec<f32>,
    trunk1: QLinear,
    val_ln_w: Option<Vec<f32>>,
    val_ln_b: Option<Vec<f32>>,
    val_fc1: Option<QLinear>,
    val_fc2: Option<QLinear>,
    value: Option<QLinear>,
    act_in: QLinear,
    act_ln_w: Vec<f32>,
    act_ln_b: Vec<f32>,
    act_q: QLinear,
    act_kv: QLinear,
    act_o: QLinear,
    act_ff: QLinear,
    query: QLinear,
    abias: QLinear,
    belief: Option<QLinear>,
    threat: Option<QLinear>,
}

impl RelTxModel {
    pub fn from_parsed(mut parsed: ParsedPmWeb) -> Result<Self, String> {
        let cfg: RelTxCfg =
            serde_json::from_value(parsed.header.cfg.clone()).map_err(|e| format!("bad tx cfg: {e}"))?;
        let map = &mut parsed.tensors;
        let emb = take_tensor(map, "emb.weight")?;
        let dim = emb.shape[1];
        let buckets = emb.shape[0];
        let ent_in = take_linear(map, "ent_in", true)?;
        let glob_in = take_linear(map, "glob_in", true)?;
        let ent_f = cfg.ent_f.unwrap_or_else(|| ent_in.in_dim.saturating_sub(dim));
        let glob_f = cfg.glob_f.unwrap_or(glob_in.in_dim);
        let rel_bias = map.remove("rel_bias").and_then(|t| t.as_f32().ok().map(|s| s.to_vec()));

        let mut blocks = Vec::with_capacity(cfg.layers);
        for i in 0..cfg.layers {
            let p = format!("blocks.{i}");
            blocks.push(RelTxEncBlock {
                ln1_w: take_f32(map, &format!("{p}.ln1.weight"))?,
                ln1_b: take_f32(map, &format!("{p}.ln1.bias"))?,
                qkv: take_linear(map, &format!("{p}.qkv"), true)?,
                out: take_linear(map, &format!("{p}.out"), true)?,
                ln2_w: take_f32(map, &format!("{p}.ln2.weight"))?,
                ln2_b: take_f32(map, &format!("{p}.ln2.bias"))?,
                ff1: take_linear(map, &format!("{p}.ff1"), true)?,
                ff2: take_linear(map, &format!("{p}.ff2"), true)?,
            });
        }
        let ln_f_w = take_f32(map, "ln_f.weight")?;
        let ln_f_b = take_f32(map, "ln_f.bias")?;
        let trunk1 = take_linear(map, "trunk1", true)?;
        let (val_ln_w, val_ln_b, val_fc1, val_fc2, value) = if cfg.val_mlp != 0 || map.contains_key("val_fc1.weight") {
            (
                Some(take_f32(map, "val_ln.weight")?),
                Some(take_f32(map, "val_ln.bias")?),
                Some(take_linear(map, "val_fc1", true)?),
                Some(take_linear(map, "val_fc2", true)?),
                None,
            )
        } else {
            (None, None, None, None, Some(take_linear(map, "value", true)?))
        };

        let act_in = take_linear(map, "act_in", true)?;
        let act_f =
            cfg.act_f.unwrap_or_else(|| act_in.in_dim.saturating_sub(dim + if cfg.act_ent != 0 { cfg.d } else { 0 }));
        let act_ln_w = take_f32(map, "act_ln.weight")?;
        let act_ln_b = take_f32(map, "act_ln.bias")?;
        let act_q = take_linear(map, "act_q", true)?;
        let act_kv = take_linear(map, "act_kv", true)?;
        let act_o = take_linear(map, "act_o", true)?;
        let act_ff = take_linear(map, "act_ff", true)?;
        let query = take_linear(map, "query", true)?;
        let abias = take_linear(map, "abias", true)?;
        let belief = if map.contains_key("belief.weight") { Some(take_linear(map, "belief", true)?) } else { None };
        let threat = if map.contains_key("threat.weight") { Some(take_linear(map, "threat", true)?) } else { None };

        Ok(Self {
            d: cfg.d,
            heads: cfg.heads,
            head_dim: cfg.d / cfg.heads,
            buckets,
            dim,
            gelu: cfg.gelu != 0,
            use_rel: cfg.rel != 0 || rel_bias.is_some(),
            rel_k: cfg.rel_k,
            act_ent: cfg.act_ent != 0,
            ent_f,
            act_f,
            glob_f,
            emb,
            ent_in,
            glob_in,
            rel_bias,
            blocks,
            ln_f_w,
            ln_f_b,
            trunk1,
            val_ln_w,
            val_ln_b,
            val_fc1,
            val_fc2,
            value,
            act_in,
            act_ln_w,
            act_ln_b,
            act_q,
            act_kv,
            act_o,
            act_ff,
            query,
            abias,
            belief,
            threat,
        })
    }

    #[inline(always)]
    fn act(&self, v: f32) -> f32 {
        if self.gelu {
            gelu_tanh(v)
        } else {
            v.max(0.0)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attn_plain(
        &self,
        q: &[f32],
        k: &[f32],
        v: &[f32],
        q_len: usize,
        kv_len: usize,
        bias: Option<&[f32]>,
        out: &mut [f32],
        scores: &mut Vec<f32>,
    ) {
        let d = self.d;
        let hd = self.head_dim;
        let scale = 1.0 / (hd as f32).sqrt();
        out[..q_len * d].fill(0.0);
        scores.resize(kv_len, 0.0);
        for h in 0..self.heads {
            let h_off = h * hd;
            for qi in 0..q_len {
                let qv = &q[qi * d + h_off..qi * d + h_off + hd];
                let mut max_s = f32::NEG_INFINITY;
                for ki in 0..kv_len {
                    let kv = &k[ki * d + h_off..ki * d + h_off + hd];
                    let b = bias.map_or(0.0, |bm| bm[(h * q_len + qi) * kv_len + ki]);
                    let s = dot_f32(qv, kv) * scale + b;
                    scores[ki] = s;
                    if s > max_s {
                        max_s = s;
                    }
                }
                let mut denom = 0.0f32;
                for score in &mut scores[..kv_len] {
                    let e = (*score - max_s).exp();
                    *score = e;
                    denom += e;
                }
                let inv = if denom > 0.0 { 1.0 / denom } else { 0.0 };
                let dst = &mut out[qi * d + h_off..qi * d + h_off + hd];
                for ki in 0..kv_len {
                    let w = scores[ki] * inv;
                    let vv = &v[ki * d + h_off..ki * d + h_off + hd];
                    for j in 0..hd {
                        dst[j] += w * vv[j];
                    }
                }
            }
        }
    }

    pub fn eval_sample(&self, sample: &SampleInput<'_>, ws: &mut Workspace) -> SampleOutput {
        let d = self.d;
        let ne = sample.ent_ids.len();
        let na = sample.act_ids.len();
        let t_len = 1 + ne;

        ws.x.resize(t_len * d, 0.0);
        let mut glob_fitted = vec![0.0f32; self.glob_f];
        fit_slice(sample.glob, self.glob_f, &mut glob_fitted);
        self.glob_in.forward_rows(&glob_fitted, 1, &mut ws.x[..d], &mut ws.q);

        if ne > 0 {
            let ein_dim = self.dim + self.ent_f;
            ws.ent_in_buf.resize(ne * ein_dim, 0.0);
            ws.emb_row.resize(self.dim, 0.0);
            for i in 0..ne {
                let cid = (sample.ent_ids[i] as usize).min(self.buckets.saturating_sub(1));
                self.emb.read_row(cid, &mut ws.emb_row);
                let dst = &mut ws.ent_in_buf[i * ein_dim..(i + 1) * ein_dim];
                dst[..self.dim].copy_from_slice(&ws.emb_row);
                let ef_src = sample.ents.get(i * sample.ent_stride..(i + 1) * sample.ent_stride).unwrap_or(&[]);
                fit_slice(ef_src, self.ent_f, &mut dst[self.dim..]);
            }
            self.ent_in.forward_rows(&ws.ent_in_buf, ne, &mut ws.x[d..t_len * d], &mut ws.q);
        }

        let has_rel = self.rel_bias.is_some();
        if let Some(ref rb) = self.rel_bias {
            ws.bias.resize(self.heads * t_len * t_len, 0.0);
            ws.bias.fill(0.0);
            if !sample.ent_rel_idx.is_empty() && !sample.ent_rel_type.is_empty() && sample.rel_k > 0 {
                let k_use = sample.rel_k.min(self.rel_k);
                for ei in 0..ne {
                    for kk in 0..k_use {
                        let off = ei * sample.rel_k + kk;
                        let (Some(&ri), Some(&rt)) = (sample.ent_rel_idx.get(off), sample.ent_rel_type.get(off)) else {
                            continue;
                        };
                        if rt >= 1 && (rt as usize) <= NUM_REL_TYPES && ri >= 0 && (ri as usize) < ne {
                            let r_idx = (rt as usize) - 1;
                            let src = 1 + ei;
                            let dst = 1 + (ri as usize);
                            for hi in 0..self.heads {
                                ws.bias[(hi * t_len + src) * t_len + dst] += rb[r_idx * self.heads + hi];
                                ws.bias[(hi * t_len + dst) * t_len + src] +=
                                    rb[(NUM_REL_TYPES + r_idx) * self.heads + hi];
                            }
                        }
                    }
                }
            }
        }

        ws.x_norm.resize(t_len * d, 0.0);
        ws.qkv.resize(t_len * 3 * d, 0.0);
        ws.q_buf.resize(t_len * d, 0.0);
        ws.k_buf.resize(t_len * d, 0.0);
        ws.v_buf.resize(t_len * d, 0.0);
        ws.attn_out.resize(t_len * d, 0.0);
        ws.proj_out.resize(t_len * d, 0.0);

        for blk in &self.blocks {
            layernorm_rows(&ws.x, &blk.ln1_w, &blk.ln1_b, t_len, d, &mut ws.x_norm);
            blk.qkv.forward_rows(&ws.x_norm, t_len, &mut ws.qkv, &mut ws.q);
            for ti in 0..t_len {
                let src = &ws.qkv[ti * 3 * d..(ti + 1) * 3 * d];
                ws.q_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[0..d]);
                ws.k_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[d..2 * d]);
                ws.v_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[2 * d..3 * d]);
            }
            self.attn_plain(
                &ws.q_buf,
                &ws.k_buf,
                &ws.v_buf,
                t_len,
                t_len,
                if has_rel { Some(ws.bias.as_slice()) } else { None },
                &mut ws.attn_out,
                &mut ws.scores,
            );
            blk.out.forward_rows(&ws.attn_out, t_len, &mut ws.proj_out, &mut ws.q);
            for i in 0..t_len * d {
                ws.x[i] += ws.proj_out[i];
            }
            layernorm_rows(&ws.x, &blk.ln2_w, &blk.ln2_b, t_len, d, &mut ws.x_norm);
            let ff = blk.ff1.out_dim;
            ws.ffn_mid.resize(t_len * ff, 0.0);
            blk.ff1.forward_rows(&ws.x_norm, t_len, &mut ws.ffn_mid, &mut ws.q);
            for v in &mut ws.ffn_mid {
                *v = self.act(*v);
            }
            blk.ff2.forward_rows(&ws.ffn_mid, t_len, &mut ws.proj_out, &mut ws.q);
            for i in 0..t_len * d {
                ws.x[i] += ws.proj_out[i];
            }
        }
        layernorm_rows(&ws.x, &self.ln_f_w, &self.ln_f_b, t_len, d, &mut ws.x_norm);
        ws.x.copy_from_slice(&ws.x_norm);

        // Mean + Max pooling over entity tokens for trunk & val_mlp
        let mut mean_e = vec![0.0f32; d];
        let mut max_e = vec![if ne > 0 { f32::NEG_INFINITY } else { 0.0 }; d];
        if ne > 0 {
            let inv = 1.0 / (ne as f32);
            for i in 0..ne {
                let row = &ws.x[(1 + i) * d..(2 + i) * d];
                for j in 0..d {
                    mean_e[j] += row[j] * inv;
                    if row[j] > max_e[j] {
                        max_e[j] = row[j];
                    }
                }
            }
        }

        let trunk_in = self.trunk1.in_dim;
        ws.vfeat.resize(trunk_in, 0.0);
        ws.vfeat.fill(0.0);
        ws.vfeat[0..d].copy_from_slice(&ws.x[0..d]);
        if trunk_in >= 2 * d {
            ws.vfeat[d..2 * d].copy_from_slice(&mean_e);
        }

        ws.trunk_h.resize(self.trunk1.out_dim, 0.0);
        self.trunk1.forward_rows(&ws.vfeat, 1, &mut ws.trunk_h, &mut ws.q);
        for v in &mut ws.trunk_h {
            *v = self.act(*v);
        }

        let value_logit = if let (Some(ref lw), Some(ref lb), Some(ref fc1), Some(ref fc2)) =
            (&self.val_ln_w, &self.val_ln_b, &self.val_fc1, &self.val_fc2)
        {
            let vlen = fc1.in_dim;
            let mut vf = vec![0.0f32; vlen];
            vf[0..d].copy_from_slice(&ws.x[0..d]);
            vf[d..2 * d].copy_from_slice(&mean_e);
            vf[2 * d..3 * d].copy_from_slice(&max_e);
            vf[3 * d..3 * d + self.glob_f].copy_from_slice(&glob_fitted);
            let mut vln = vec![0.0f32; vlen];
            layernorm_rows(&vf, lw, lb, 1, vlen, &mut vln);
            let mut vh = vec![0.0f32; fc1.out_dim];
            fc1.forward_rows(&vln, 1, &mut vh, &mut ws.q);
            for v in &mut vh {
                *v = self.act(*v);
            }
            let mut vout = vec![0.0f32; fc2.out_dim];
            fc2.forward_rows(&vh, 1, &mut vout, &mut ws.q);
            if fc2.out_dim == 1 {
                vout[0]
            } else {
                hl_gauss_to_logit(&vout)
            }
        } else if let Some(ref val) = self.value {
            let mut vout = vec![0.0f32; val.out_dim];
            val.forward_rows(&ws.trunk_h, 1, &mut vout, &mut ws.q);
            vout[0]
        } else {
            0.0
        };

        let threat = if let Some(ref th) = self.threat {
            let mut out = vec![0.0f32; th.out_dim];
            th.forward_rows(&ws.trunk_h, 1, &mut out, &mut ws.q);
            out
        } else {
            Vec::new()
        };

        if na == 0 {
            return SampleOutput {
                logits: Vec::new(),
                value_logit,
                threat,
                act_q: Vec::new(),
                trunk_h: ws.trunk_h.clone(),
            };
        }

        let ain_dim = self.act_in.in_dim;
        ws.act_in_buf.resize(na * ain_dim, 0.0);
        ws.emb_row.resize(self.dim, 0.0);
        for i in 0..na {
            let cid = (sample.act_ids[i] as usize).min(self.buckets.saturating_sub(1));
            self.emb.read_row(cid, &mut ws.emb_row);
            let dst = &mut ws.act_in_buf[i * ain_dim..(i + 1) * ain_dim];
            dst[..self.dim].copy_from_slice(&ws.emb_row);
            let af_src = sample.acts.get(i * sample.act_stride..(i + 1) * sample.act_stride).unwrap_or(&[]);
            fit_slice(af_src, self.act_f, &mut dst[self.dim..self.dim + self.act_f]);
            if self.act_ent && ain_dim >= self.dim + self.act_f + d {
                let ctx_dst = &mut dst[self.dim + self.act_f..self.dim + self.act_f + d];
                let ae = sample.act_ent_idx.get(i).copied().unwrap_or(-1);
                if ae >= 0 && (ae as usize) < ne {
                    let ti = 1 + (ae as usize);
                    ctx_dst.copy_from_slice(&ws.x[ti * d..(ti + 1) * d]);
                } else {
                    ctx_dst.fill(0.0);
                }
            }
        }
        ws.act_state.resize(na * d, 0.0);
        self.act_in.forward_rows(&ws.act_in_buf, na, &mut ws.act_state, &mut ws.q);
        ws.act_norm.resize(na * d, 0.0);
        layernorm_rows(&ws.act_state, &self.act_ln_w, &self.act_ln_b, na, d, &mut ws.act_norm);
        ws.q_buf.resize(na * d, 0.0);
        self.act_q.forward_rows(&ws.act_norm, na, &mut ws.q_buf, &mut ws.q);
        ws.pool_kv.resize(t_len * 2 * d, 0.0);
        self.act_kv.forward_rows(&ws.x, t_len, &mut ws.pool_kv, &mut ws.q);
        ws.k_buf.resize(t_len * d, 0.0);
        ws.v_buf.resize(t_len * d, 0.0);
        for ti in 0..t_len {
            let src = &ws.pool_kv[ti * 2 * d..(ti + 1) * 2 * d];
            ws.k_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[0..d]);
            ws.v_buf[ti * d..(ti + 1) * d].copy_from_slice(&src[d..2 * d]);
        }
        ws.attn_out.resize(na * d, 0.0);
        self.attn_plain(&ws.q_buf, &ws.k_buf, &ws.v_buf, na, t_len, None, &mut ws.attn_out, &mut ws.scores);
        ws.proj_out.resize(na * d, 0.0);
        self.act_o.forward_rows(&ws.attn_out, na, &mut ws.proj_out, &mut ws.q);
        for i in 0..na * d {
            ws.act_state[i] += ws.proj_out[i];
        }
        // Residual action FFN: a = a + act(act_ff(a))
        self.act_ff.forward_rows(&ws.act_state, na, &mut ws.proj_out, &mut ws.q);
        for i in 0..na * d {
            ws.act_state[i] += self.act(ws.proj_out[i]);
        }

        ws.pol_q.resize(d, 0.0);
        self.query.forward_rows(&ws.trunk_h, 1, &mut ws.pol_q, &mut ws.q);
        let mut abias_out = vec![0.0f32; na];
        self.abias.forward_rows(&ws.act_state, na, &mut abias_out, &mut ws.q);
        let mut logits = vec![0.0f32; na];
        for i in 0..na {
            logits[i] = dot_f32(&ws.pol_q, &ws.act_state[i * d..(i + 1) * d]) + abias_out[i];
        }

        SampleOutput { logits, value_logit, threat, act_q: Vec::new(), trunk_h: ws.trunk_h.clone() }
    }
}

/// Unified loaded browser/native `.pmweb` neural model (`Rel-Tx`, `TxV2`, or `TxV3`).
#[derive(Clone, Debug)]
pub enum PmWebModel {
    RelTx(Box<RelTxModel>),
    TxV2(Box<TxV23Model>),
    TxV3(Box<TxV23Model>),
}

impl PmWebModel {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let parsed = crate::format::parse_pmweb(bytes)?;
        match parsed.header.arch.as_str() {
            "txv3" => Ok(PmWebModel::TxV3(Box::new(TxV23Model::from_parsed(parsed, true)?))),
            "txv2" => Ok(PmWebModel::TxV2(Box::new(TxV23Model::from_parsed(parsed, false)?))),
            "tx" => Ok(PmWebModel::RelTx(Box::new(RelTxModel::from_parsed(parsed)?))),
            other => Err(format!("unsupported pmweb arch {other:?}")),
        }
    }

    pub fn arch_name(&self) -> &'static str {
        match self {
            PmWebModel::RelTx(_) => "tx",
            PmWebModel::TxV2(_) => "txv2",
            PmWebModel::TxV3(_) => "txv3",
        }
    }

    pub fn buckets(&self) -> usize {
        match self {
            PmWebModel::RelTx(m) => m.buckets,
            PmWebModel::TxV2(m) | PmWebModel::TxV3(m) => m.buckets,
        }
    }

    pub fn has_belief(&self) -> bool {
        match self {
            PmWebModel::RelTx(m) => m.belief.is_some(),
            PmWebModel::TxV2(_) | PmWebModel::TxV3(_) => true,
        }
    }

    pub fn belief(&self, h: &[f32], cards: &[u32], ws: &mut Workspace) -> Vec<f32> {
        match self {
            PmWebModel::RelTx(m) => {
                let Some(ref bl) = m.belief else { return vec![0.0; cards.len()] };
                if h.len() != bl.in_dim {
                    return vec![0.0; cards.len()];
                }
                let mut q = vec![0.0f32; bl.out_dim];
                bl.forward_rows(h, 1, &mut q, &mut ws.q);
                ws.emb_row.resize(m.dim, 0.0);
                cards
                    .iter()
                    .map(|&c| {
                        let cid = (c as usize).min(m.buckets.saturating_sub(1));
                        m.emb.read_row(cid, &mut ws.emb_row);
                        dot_f32(&ws.emb_row, &q)
                    })
                    .collect()
            }
            PmWebModel::TxV2(m) | PmWebModel::TxV3(m) => {
                if h.len() != m.belief.in_dim {
                    return vec![0.0; cards.len()];
                }
                let mut q = vec![0.0f32; m.belief.out_dim];
                m.belief.forward_rows(h, 1, &mut q, &mut ws.q);
                ws.emb_row.resize(m.d_card, 0.0);
                cards
                    .iter()
                    .map(|&c| {
                        let cid = (c as usize).min(m.buckets.saturating_sub(1));
                        m.emb.read_row(cid, &mut ws.emb_row);
                        dot_f32(&ws.emb_row, &q) + m.belief_bias
                    })
                    .collect()
            }
        }
    }

    pub fn has_threat(&self) -> bool {
        match self {
            PmWebModel::RelTx(m) => m.threat.is_some(),
            PmWebModel::TxV2(_) | PmWebModel::TxV3(_) => true,
        }
    }

    pub fn threat(&self, h: &[f32], ws: &mut Workspace) -> Vec<f32> {
        match self {
            PmWebModel::RelTx(m) => {
                let Some(ref th) = m.threat else { return Vec::new() };
                if h.len() != th.in_dim {
                    return Vec::new();
                }
                let mut out = vec![0.0f32; th.out_dim];
                th.forward_rows(h, 1, &mut out, &mut ws.q);
                out
            }
            PmWebModel::TxV2(m) | PmWebModel::TxV3(m) => {
                if h.len() != m.threat.in_dim {
                    return Vec::new();
                }
                let mut out = vec![0.0f32; m.threat.out_dim];
                m.threat.forward_rows(h, 1, &mut out, &mut ws.q);
                out
            }
        }
    }

    pub fn eval_sample(&self, sample: &SampleInput<'_>, ws: &mut Workspace) -> SampleOutput {
        match self {
            PmWebModel::RelTx(m) => m.eval_sample(sample, ws),
            PmWebModel::TxV2(m) | PmWebModel::TxV3(m) => m.eval_sample(sample, ws),
        }
    }

    pub fn eval_batch(&self, samples: &[SampleInput<'_>], ws: &mut Workspace) -> Vec<SampleOutput> {
        samples.iter().map(|s| self.eval_sample(s, ws)).collect()
    }
}
