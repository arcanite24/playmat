//! A small policy and value network, run on the CPU in plain Rust (#390 Track B). Trained by `rust/rl` (PyTorch),
//! written as a `.pmnet` file: one line of JSON naming each tensor and its shape, then the tensors as little-endian
//! f32 in that order.
//!
//! Fast CPU execution:
//! - Linear weights are repacked at load time into `[out_blocks, inp, 8]` panels (`wp`) for a 4x8 register-blocked
//!   SIMD GEMM (`matmul_rows`) that vectorizes cleanly to AVX2 FMA on x86_64 and NEON FMLA on ARM64 without horizontal
//!   reductions.
//! - `Tx::forward` and `Tx::state` reuse a thread-local flat `TxWorkspace` (zero per-layer heap allocations and no
//!   `Vec<Vec<f32>>` Q/K/V copies).
//! - Supports both v1 `Tx` checkpoints (ReLU + linear value head) and upgraded `Tx` checkpoints (`val_mlp=1` dedicated
//!   2-layer value head reading `[t0, mean_ent, max_ent, glob]`, and `gelu=1` tanh-approx GELU).

use crate::fm::Fm;
use crate::obs::{
    self, Obs, ACT_F, ACT_F_V4, ACT_F_V5, BELIEF_META_F, BELIEF_META_F_V5, ENT_F, ENT_F_V4, ENT_F_V5, GLOB_F,
    GLOB_F_V1, GLOB_F_V2, GLOB_F_V3, GLOB_F_V4, GLOB_F_V5, MAX_ENT, MAX_ENT_V4, NO_ENT, NUM_REL_TYPES, REL_K,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[inline(always)]
fn act_val(x: f32, gelu: bool) -> f32 {
    if gelu {
        // Matches PyTorch F.gelu(x, approximate="tanh")
        const K: f32 = 0.797_884_6; // sqrt(2 / pi)
        0.5 * x * (1.0 + (K * (x + 0.044_715 * x * x * x)).stanh())
    } else {
        x.max(0.0)
    }
}

/// A dense layer: `w` is `[out][in]` flat, plus `wp` repacked into `[out/8][in][8]` panels for 4x8 SIMD GEMM.
#[derive(Clone, Debug, Default)]
pub struct Linear {
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub inp: usize,
    pub out: usize,
    /// Repacked weights: `blocks = out / 8` panels of `inp * 8` floats (contiguous 8 output lanes per `k`).
    wp: Vec<f32>,
}

impl Linear {
    pub fn new(w: Vec<f32>, b: Vec<f32>, out: usize, inp: usize) -> Linear {
        let blocks = out / 8;
        let mut wp = vec![0f32; blocks * inp * 8];
        for blk in 0..blocks {
            let ob = blk * 8;
            let dst_blk = &mut wp[blk * inp * 8..(blk + 1) * inp * 8];
            for k in 0..inp {
                let dst = &mut dst_blk[k * 8..(k + 1) * 8];
                for j in 0..8 {
                    dst[j] = w[(ob + j) * inp + k];
                }
            }
        }
        Linear { w, b, inp, out, wp }
    }

    /// Single-row apply into `y` (`y` resized to `self.out`).
    #[inline]
    fn apply(&self, x: &[f32], y: &mut Vec<f32>, relu: bool) {
        self.apply_act(x, y, relu, false);
    }

    fn apply_act(&self, x: &[f32], y: &mut Vec<f32>, do_act: bool, gelu: bool) {
        debug_assert_eq!(x.len(), self.inp);
        y.resize(self.out, 0.0);
        let inp = self.inp;
        let blocks = self.out / 8;
        for blk in 0..blocks {
            let ob = blk * 8;
            let mut acc = [
                self.b[ob],
                self.b[ob + 1],
                self.b[ob + 2],
                self.b[ob + 3],
                self.b[ob + 4],
                self.b[ob + 5],
                self.b[ob + 6],
                self.b[ob + 7],
            ];
            let panel = &self.wp[blk * inp * 8..(blk + 1) * inp * 8];
            for (k, &xk) in x.iter().enumerate() {
                let w = &panel[k * 8..(k + 1) * 8];
                for j in 0..8 {
                    acc[j] += xk * w[j];
                }
            }
            if do_act {
                for j in 0..8 {
                    y[ob + j] = act_val(acc[j], gelu);
                }
            } else {
                y[ob..ob + 8].copy_from_slice(&acc);
            }
        }
        for o in blocks * 8..self.out {
            let row = &self.w[o * inp..(o + 1) * inp];
            let s = self.b[o] + dot(row, x);
            y[o] = if do_act { act_val(s, gelu) } else { s };
        }
    }

    /// The strict build's matrix product: per output, the bias and then each input in order, exactly as `apply_act`
    /// sums a single row (no fused multiply-add: Rust never fuses on its own), eight rows at a time (then four, then
    /// one) so each weight panel is read once per block. `y` is sized already.
    #[cfg(feature = "strict")]
    fn strict_rows(&self, x: &[f32], rows: usize, y: &mut [f32], do_act: bool, gelu: bool, add_to_y: bool) {
        let inp = self.inp;
        let mut r0 = 0;
        while r0 < rows {
            let left = rows - r0;
            let n = if left >= 8 {
                self.strict_block::<8>(&x[r0 * inp..(r0 + 8) * inp], &mut y[r0 * self.out..], do_act, gelu, add_to_y);
                8
            } else if left >= 4 {
                self.strict_block::<4>(&x[r0 * inp..(r0 + 4) * inp], &mut y[r0 * self.out..], do_act, gelu, add_to_y);
                4
            } else {
                self.strict_block::<1>(&x[r0 * inp..(r0 + 1) * inp], &mut y[r0 * self.out..], do_act, gelu, add_to_y);
                1
            };
            r0 += n;
        }
    }

    /// `R` rows of the strict product: `x` is `[R, inp]`, `y` starts at the first of them
    #[cfg(feature = "strict")]
    #[inline(always)]
    fn strict_block<const R: usize>(&self, x: &[f32], y: &mut [f32], do_act: bool, gelu: bool, add_to_y: bool) {
        let (inp, out) = (self.inp, self.out);
        let blocks = out / 8;
        assert!(x.len() == R * inp && y.len() >= R * out);
        let xs: [&[f32]; R] = std::array::from_fn(|r| &x[r * inp..(r + 1) * inp]);
        let fin = |acc: f32| if do_act { act_val(acc, gelu) } else { acc };
        for blk in 0..blocks {
            let ob = blk * 8;
            let mut b8 = [0f32; 8];
            b8.copy_from_slice(&self.b[ob..ob + 8]);
            let mut acc = [b8; R];
            let panel = &self.wp[blk * inp * 8..(blk + 1) * inp * 8];
            for (k, w) in panel.as_chunks::<8>().0.iter().enumerate() {
                for r in 0..R {
                    let v = xs[r][k];
                    for j in 0..8 {
                        acc[r][j] += v * w[j];
                    }
                }
            }
            for (r, a) in acc.iter().enumerate() {
                let dst = &mut y[r * out + ob..r * out + ob + 8];
                for (d, &v) in dst.iter_mut().zip(a) {
                    let v = fin(v);
                    *d = if add_to_y { *d + v } else { v };
                }
            }
        }
        for (r, xr) in xs.iter().enumerate() {
            for o in blocks * 8..out {
                let v = fin(self.b[o] + dot(&self.w[o * inp..(o + 1) * inp], xr));
                let d = &mut y[r * out + o];
                *d = if add_to_y { *d + v } else { v };
            }
        }
    }

    /// Flat batched matmul: `x` is `[rows, inp]`, writes `y` as `[rows, out]`.
    /// Uses `matrixmultiply::sgemm` (AVX2+FMA / NEON cache-blocked microkernels) for multi-row projections,
    /// and the packed 8-lane kernel for single rows.
    fn matmul_rows(&self, x: &[f32], rows: usize, y: &mut Vec<f32>, do_act: bool, gelu: bool, add_to_y: bool) {
        let inp = self.inp;
        let out = self.out;
        debug_assert_eq!(x.len(), rows * inp);
        if rows == 0 {
            if !add_to_y {
                y.clear();
            }
            return;
        }
        if rows == 1 && !add_to_y {
            self.apply_act(x, y, do_act, gelu);
            return;
        }
        if !add_to_y {
            y.resize(rows * out, 0.0);
        } else {
            debug_assert_eq!(y.len(), rows * out);
            debug_assert!(!do_act, "add_to_y with activation not supported");
        }
        // the strict build skips `matrixmultiply`, whose kernels (AVX2 and FMA, NEON) round differently per machine,
        // for the packed 8-lane loop: the same sums in the same order everywhere (crate::fm)
        #[cfg(feature = "strict")]
        {
            self.strict_rows(x, rows, y, do_act, gelu, add_to_y);
            return;
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "strict")))]
        {
            static USE_WGPU: OnceLock<bool> = OnceLock::new();
            let use_wgpu = *USE_WGPU.get_or_init(|| std::env::var("PLAYMAT_WGPU").as_deref() == Ok("1"));
            if use_wgpu && rows * out * inp >= 65_536 {
                if let Ok(ctx) = crate::gpu_wgpu::WgpuContext::global() {
                    if ctx.matmul_rows(x, &self.w, &self.b, rows, inp, out, y, do_act, gelu, add_to_y).is_ok() {
                        return;
                    }
                }
            }
        }
        #[allow(unreachable_code)]
        let beta = if add_to_y { 1.0 } else { 0.0 };
        unsafe {
            matrixmultiply::sgemm(
                rows,
                inp,
                out,
                1.0,
                x.as_ptr(),
                inp as isize,
                1,
                self.w.as_ptr(),
                1,
                inp as isize,
                beta,
                y.as_mut_ptr(),
                out as isize,
                1,
            );
        }
        if do_act {
            if gelu {
                for r in 0..rows {
                    let row = &mut y[r * out..(r + 1) * out];
                    for (dst, &b) in row.iter_mut().zip(&self.b) {
                        *dst = act_val(*dst + b, true);
                    }
                }
            } else {
                for r in 0..rows {
                    let row = &mut y[r * out..(r + 1) * out];
                    for (dst, &b) in row.iter_mut().zip(&self.b) {
                        *dst = (*dst + b).max(0.0);
                    }
                }
            }
        } else {
            for r in 0..rows {
                let row = &mut y[r * out..(r + 1) * out];
                for (dst, &b) in row.iter_mut().zip(&self.b) {
                    *dst += b;
                }
            }
        }
    }
}

/// A dot product in 8 lanes: the compiler vectorizes it (one running sum can't be reordered, so it doesn't)
#[inline]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mut acc = [0f32; 8];
    let (ac, ar) = a.as_chunks::<8>();
    let (bc, br) = b.as_chunks::<8>();
    for (x, y) in ac.iter().zip(bc) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    let mut s = acc.iter().sum::<f32>();
    for (x, y) in ar.iter().zip(br) {
        s += x * y;
    }
    s
}

#[inline]
fn obs_ent_stride(o: &Obs) -> usize {
    o.ents.len().checked_div(o.n_ents()).unwrap_or(ENT_F)
}

#[inline]
fn obs_act_stride(o: &Obs) -> usize {
    o.acts.len().checked_div(o.n_acts()).unwrap_or(ACT_F)
}

#[inline]
fn obs_rel_stride(o: &Obs) -> usize {
    let n = o.n_ents();
    if n > 0 && o.ent_rel_idx.len() == n * REL_K && o.ent_rel_type.len() == n * REL_K {
        REL_K
    } else {
        1
    }
}

/// The first network (#390): entities pooled by mean and max
#[derive(Debug, Clone)]
pub struct Mlp {
    pub name: String,
    pub emb: Vec<f32>,
    pub dim: usize,
    pub ent_f: usize,
    pub act_f: usize,
    pub ent1: Linear,
    pub ent2: Linear,
    pub glob1: Linear,
    pub trunk1: Linear,
    pub trunk2: Linear,
    pub value: Linear,
    pub act1: Linear,
    pub act2: Linear,
    pub query: Linear,
    pub abias: Linear,
    pub belief: Option<Linear>,
}

/// The network's outputs for one observation
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Output {
    /// one logit per action
    pub logits: Vec<f32>,
    /// the logit of the seat winning
    pub value: f32,
    /// the state, for the belief
    pub h: Vec<f32>,
    /// optional per-action Q probability in (0, 1) from `TxV2` `act_q_head` (empty when model has no `act_q`)
    pub act_q: Vec<f32>,
}

impl Mlp {
    /// Reads a `.pmnet` file's bytes
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Mlp, String> {
        let (_, mut tensors) = read(bytes)?;
        let mut take = |base: &str| -> Result<Linear, String> { take_linear(&mut tensors, base) };
        let ent1 = take("ent1")?;
        let ent2 = take("ent2")?;
        let glob1 = take("glob1")?;
        let trunk1 = take("trunk1")?;
        let trunk2 = take("trunk2")?;
        let value = take("value")?;
        let act1 = take("act1")?;
        let act2 = take("act2")?;
        let query = take("query")?;
        let abias = take("abias")?;
        let belief = take("belief").ok();
        let (es, emb) = tensors.remove("emb.weight").ok_or("no emb.weight")?;
        let dim = es[1];
        let ent_f = ent1.inp.saturating_sub(dim);
        let act_f = act1.inp.saturating_sub(dim);
        if !matches!(ent_f, ENT_F | ENT_F_V5 | ENT_F_V4)
            || ent1.inp != dim + ent_f
            || !matches!(glob1.inp, GLOB_F | GLOB_F_V5 | GLOB_F_V4 | GLOB_F_V3 | GLOB_F_V2 | GLOB_F_V1)
            || !matches!(act_f, ACT_F | ACT_F_V5 | ACT_F_V4)
            || act1.inp != dim + act_f
        {
            return Err(format!(
                "{name}: made for other features (entity {}, global {}, action {}; this build has {}/{}, {}..{}, {}/{})",
                ent1.inp.saturating_sub(dim),
                glob1.inp,
                act1.inp.saturating_sub(dim),
                ENT_F_V4,
                ENT_F,
                GLOB_F_V1,
                GLOB_F,
                ACT_F_V4,
                ACT_F
            ));
        }
        Ok(Mlp {
            name: name.to_string(),
            emb,
            dim,
            ent_f,
            act_f,
            ent1,
            ent2,
            glob1,
            trunk1,
            trunk2,
            value,
            act1,
            act2,
            query,
            abias,
            belief,
        })
    }

    fn embedding(&self, id: u32) -> &[f32] {
        let i = (id as usize).min(self.emb.len() / self.dim - 1);
        &self.emb[i * self.dim..(i + 1) * self.dim]
    }

    /// The state `h` and the value
    pub fn state(&self, o: &Obs) -> (Vec<f32>, f32) {
        let h1 = self.ent2.out;
        let mut mean = vec![0f32; h1];
        let mut max = vec![0f32; h1];
        let n = o.n_ents();
        let ent_stride = obs_ent_stride(o);
        let (mut x, mut y, mut z) = (Vec::with_capacity(self.ent1.inp), Vec::new(), Vec::new());
        for i in 0..n {
            x.clear();
            x.extend_from_slice(self.embedding(o.ent_ids[i]));
            let row = &o.ents[i * ent_stride..(i + 1) * ent_stride];
            let take_e = self.ent_f.min(row.len());
            x.extend_from_slice(&row[..take_e]);
            if take_e < self.ent_f {
                x.resize(self.dim + self.ent_f, 0.0);
            }
            self.ent1.apply(&x, &mut y, true);
            self.ent2.apply(&y, &mut z, true);
            for k in 0..h1 {
                mean[k] += z[k] / n as f32;
                max[k] = if i == 0 { z[k] } else { max[k].max(z[k]) };
            }
        }
        let mut gbuf = [0f32; GLOB_F];
        let gn = self.glob1.inp.min(o.glob.len());
        gbuf[..gn].copy_from_slice(&o.glob[..gn]);
        self.glob1.apply(&gbuf[..self.glob1.inp], &mut y, true);
        let mut t = mean;
        t.extend(max);
        t.extend_from_slice(&y);
        self.trunk1.apply(&t, &mut y, true);
        let mut h = Vec::new();
        self.trunk2.apply(&y, &mut h, true);
        self.value.apply(&h, &mut y, false);
        (h, y[0])
    }

    /// Every action's logit, and the value
    pub fn forward(&self, o: &Obs) -> Output {
        let (h, value) = self.state(o);
        let mut q = Vec::new();
        self.query.apply(&h, &mut q, false);
        let act_stride = obs_act_stride(o);
        let (mut x, mut y, mut a, mut b) = (Vec::with_capacity(self.act1.inp), Vec::new(), Vec::new(), Vec::new());
        let mut logits = Vec::with_capacity(o.n_acts());
        for i in 0..o.n_acts() {
            x.clear();
            x.extend_from_slice(self.embedding(o.act_ids[i]));
            let row = &o.acts[i * act_stride..(i + 1) * act_stride];
            let take_a = self.act_f.min(row.len());
            x.extend_from_slice(&row[..take_a]);
            if take_a < self.act_f {
                x.resize(self.dim + self.act_f, 0.0);
            }
            self.act1.apply(&x, &mut y, true);
            self.act2.apply(&y, &mut a, false);
            self.abias.apply(&a, &mut b, false);
            logits.push(dot(&q, &a) + b[0]);
        }
        Output { logits, value, h, act_q: Vec::new() }
    }

    /// Each card's logit of being in the opponent's hand, from the state `h` (0 for a net without a belief head)
    pub fn belief(&self, h: &[f32], cards: &[u32]) -> Vec<f32> {
        let Some(bl) = &self.belief else { return vec![0.0; cards.len()] };
        let mut q = Vec::new();
        bl.apply(h, &mut q, false);
        cards.iter().map(|c| dot(self.embedding(*c), &q)).collect()
    }
}

/// A `.pmnet` file's header and tensors by name
type Tensors = HashMap<String, (Vec<usize>, Vec<f32>)>;

fn read(bytes: &[u8]) -> Result<(serde_json::Value, Tensors), String> {
    let nl = bytes.iter().position(|b| *b == b'\n').ok_or("no header line")?;
    let header: serde_json::Value = serde_json::from_slice(&bytes[..nl]).map_err(|e| e.to_string())?;
    let mut data = &bytes[nl + 1..];
    let mut tensors = HashMap::new();
    for t in header["tensors"].as_array().ok_or("no tensors")? {
        let tname = t[0].as_str().ok_or("tensor name")?.to_string();
        let shape: Vec<usize> =
            t[1].as_array().ok_or("tensor shape")?.iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
        let n: usize = shape.iter().product();
        if data.len() < n * 4 {
            return Err(format!("{tname}: file too short"));
        }
        let v = data[..n * 4].as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        data = &data[n * 4..];
        tensors.insert(tname, (shape, v));
    }
    Ok((header, tensors))
}

#[derive(Clone, Debug, Default)]
pub struct LayerNorm {
    pub w: Vec<f32>,
    pub b: Vec<f32>,
}

impl LayerNorm {
    #[inline]
    fn apply_slice(&self, x: &[f32], y: &mut [f32]) {
        let n = x.len() as f32;
        let mean = x.iter().sum::<f32>() / n;
        let var = x
            .iter()
            .map(|&v| {
                let d = v - mean;
                d * d
            })
            .sum::<f32>()
            / n;
        let inv = 1.0 / (var + 1e-5).sqrt();
        for ((&v, (&w, &b)), dst) in x.iter().zip(self.w.iter().zip(&self.b)).zip(y.iter_mut()) {
            *dst = (v - mean) * inv * w + b;
        }
    }

    fn apply_rows(&self, x: &[f32], rows: usize, y: &mut Vec<f32>) {
        let d = self.w.len();
        y.resize(rows * d, 0.0);
        for r in 0..rows {
            self.apply_slice(&x[r * d..(r + 1) * d], &mut y[r * d..(r + 1) * d]);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub ln1: LayerNorm,
    pub qkv: Linear,
    pub out: Linear,
    pub ln2: LayerNorm,
    pub ff1: Linear,
    pub ff2: Linear,
}

#[derive(Clone, Debug)]
pub struct ValMlp {
    pub ln: LayerNorm,
    pub fc1: Linear,
    pub fc2: Linear,
}

/// Reusable thread-local scratch buffers for `Tx::forward` / `Tx::state` (zero heap allocs in the hot loop).
#[derive(Default)]
struct TxWorkspace {
    ent_in_buf: Vec<f32>,
    x: Vec<f32>,
    norm: Vec<f32>,
    qkv: Vec<f32>,
    att: Vec<f32>,
    ff: Vec<f32>,
    scores: Vec<f32>,
    rel_offs: Vec<u32>,
    rel_edges: Vec<(u16, u8)>,
    act_in_buf: Vec<f32>,
    act: Vec<f32>,
    act_norm: Vec<f32>,
    act_q: Vec<f32>,
    act_kv: Vec<f32>,
    act_att: Vec<f32>,
    act_bias: Vec<f32>,
    tmp1: Vec<f32>,
    tmp2: Vec<f32>,
    tmp3: Vec<f32>,
}

thread_local! {
    static TX_WS: RefCell<TxWorkspace> = RefCell::new(TxWorkspace::default());
}

/// The transformer network (#400 R2; `rust/rl/model.py` `Tx`): a global token and one per entity through pre-norm
/// self-attention blocks, then each candidate attending to the tokens once.
#[derive(Clone, Debug, Default)]
pub struct Tx {
    pub name: String,
    pub emb: Vec<f32>,
    pub dim: usize,
    pub d: usize,
    pub heads: usize,
    pub gelu: bool,
    pub ent_f: usize,
    pub glob_f: usize,
    pub act_f: usize,
    pub rel_bias: Option<Vec<f32>>,
    pub act_ent: bool,
    pub ent_in: Linear,
    pub glob_in: Linear,
    pub blocks: Vec<Block>,
    pub ln_f: LayerNorm,
    pub trunk1: Linear,
    pub value: Option<Linear>,
    pub val_mlp: Option<ValMlp>,
    pub belief: Linear,
    pub threat: Option<Linear>,
    pub act_in: Linear,
    pub act_ln: LayerNorm,
    pub act_q: Linear,
    pub act_kv: Linear,
    pub act_o: Linear,
    pub act_ff: Linear,
    pub query: Linear,
    pub abias: Linear,
}

type RelCsr<'a> = (&'a [u32], &'a [(u16, u8)], &'a [f32]);

/// Flat multi-head attention reading strided Q, K, V directly from buffers (`qkv` or `act_q`/`act_kv`).
/// Relational biases `rel` use pre-extracted CSR `(rel_offs, rel_edges, rb)` built once per observation.
#[allow(clippy::too_many_arguments)]
fn attend_strided(
    q: &[f32],
    q_stride: usize,
    q_off: usize,
    nq: usize,
    k: &[f32],
    k_stride: usize,
    k_off: usize,
    v: &[f32],
    v_stride: usize,
    v_off: usize,
    nk: usize,
    d: usize,
    heads: usize,
    rel: Option<RelCsr<'_>>,
    out: &mut Vec<f32>,
    scores: &mut Vec<f32>,
) {
    let hd = d / heads;
    let scale = 1.0 / (hd as f32).sqrt();
    out.resize(nq * d, 0.0);
    out.fill(0.0);
    scores.resize(nk, 0.0);
    for qi in 0..nq {
        let q_base = qi * q_stride + q_off;
        let out_base = qi * d;
        let q_edges: &[(u16, u8)] = match rel {
            Some((offs, edges, _)) if qi + 1 < offs.len() => &edges[offs[qi] as usize..offs[qi + 1] as usize],
            _ => &[],
        };
        for h in 0..heads {
            let ho = h * hd;
            let qr = &q[q_base + ho..q_base + ho + hd];
            let mut m = f32::MIN;
            for j in 0..nk {
                let kr = &k[j * k_stride + k_off + ho..j * k_stride + k_off + ho + hd];
                let s = dot(qr, kr) * scale;
                scores[j] = s;
                m = m.max(s);
            }
            if let Some((_, _, rb)) = rel {
                for &(j_u16, row_u8) in q_edges {
                    let j = j_u16 as usize;
                    scores[j] += rb[row_u8 as usize * heads + h];
                    m = m.max(scores[j]);
                }
            }
            let mut z = 0.0f32;
            for s in scores.iter_mut() {
                *s = (*s - m).sexp();
                z += *s;
            }
            let inv_z = 1.0 / z;
            let o = &mut out[out_base + ho..out_base + ho + hd];
            for j in 0..nk {
                let p = scores[j] * inv_z;
                let vr = &v[j * v_stride + v_off + ho..j * v_stride + v_off + ho + hd];
                for (oo, &vv) in o.iter_mut().zip(vr) {
                    *oo += p * vv;
                }
            }
        }
    }
}

fn take_linear(t: &mut Tensors, b: &str) -> Result<Linear, String> {
    let (ws, w) = t.remove(&format!("{b}.weight")).ok_or(format!("no {b}.weight"))?;
    let (_, bb) = t.remove(&format!("{b}.bias")).ok_or(format!("no {b}.bias"))?;
    Ok(Linear::new(w, bb, ws[0], ws[1]))
}

fn take_norm(t: &mut Tensors, b: &str) -> Result<LayerNorm, String> {
    let (_, w) = t.remove(&format!("{b}.weight")).ok_or(format!("no {b}.weight"))?;
    let (_, bb) = t.remove(&format!("{b}.bias")).ok_or(format!("no {b}.bias"))?;
    Ok(LayerNorm { w, b: bb })
}

impl Tx {
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Tx, String> {
        let (header, mut t) = read(bytes)?;
        let cfg = &header["config"];
        let d = cfg["d"].as_u64().ok_or("no d")? as usize;
        let heads = cfg["heads"].as_u64().ok_or("no heads")? as usize;
        let layers = cfg["layers"].as_u64().ok_or("no layers")? as usize;
        let gelu = cfg["gelu"].as_u64().unwrap_or(0) != 0;
        let use_val_mlp = cfg["val_mlp"].as_u64().unwrap_or(0) != 0;
        let use_rel = cfg["rel"].as_u64().unwrap_or(0) != 0;
        let act_ent = cfg["act_ent"].as_u64().unwrap_or(0) != 0;
        let t = &mut t;
        let mut blocks = Vec::new();
        for i in 0..layers {
            let p = format!("blocks.{i}");
            blocks.push(Block {
                ln1: take_norm(t, &format!("{p}.ln1"))?,
                qkv: take_linear(t, &format!("{p}.qkv"))?,
                out: take_linear(t, &format!("{p}.out"))?,
                ln2: take_norm(t, &format!("{p}.ln2"))?,
                ff1: take_linear(t, &format!("{p}.ff1"))?,
                ff2: take_linear(t, &format!("{p}.ff2"))?,
            });
        }
        let (es, emb) = t.remove("emb.weight").ok_or("no emb.weight")?;
        let rel_bias = if use_rel {
            let (rs, rb) = t.remove("rel_bias").ok_or("no rel_bias")?;
            if rs != vec![2 * NUM_REL_TYPES, heads] {
                return Err(format!("{name}: bad rel_bias shape {rs:?}"));
            }
            Some(rb)
        } else {
            None
        };
        let (value, val_mlp) = if use_val_mlp {
            (
                None,
                Some(ValMlp {
                    ln: take_norm(t, "val_ln")?,
                    fc1: take_linear(t, "val_fc1")?,
                    fc2: take_linear(t, "val_fc2")?,
                }),
            )
        } else {
            (Some(take_linear(t, "value")?), None)
        };
        let glob_in = take_linear(t, "glob_in")?;
        let glob_f = glob_in.inp;
        let ent_in = take_linear(t, "ent_in")?;
        let act_in = take_linear(t, "act_in")?;
        let dim = es[1];
        let ent_f = ent_in.inp.saturating_sub(dim);
        let ctx_d = if act_ent { d } else { 0 };
        let act_f = act_in.inp.saturating_sub(dim + ctx_d);
        let net = Tx {
            name: name.to_string(),
            emb,
            dim,
            d,
            heads,
            gelu,
            ent_f,
            glob_f,
            act_f,
            rel_bias,
            act_ent,
            ent_in,
            glob_in,
            blocks,
            ln_f: take_norm(t, "ln_f")?,
            trunk1: take_linear(t, "trunk1")?,
            value,
            val_mlp,
            belief: take_linear(t, "belief")?,
            threat: take_linear(t, "threat").ok(),
            act_in,
            act_ln: take_norm(t, "act_ln")?,
            act_q: take_linear(t, "act_q")?,
            act_kv: take_linear(t, "act_kv")?,
            act_o: take_linear(t, "act_o")?,
            act_ff: take_linear(t, "act_ff")?,
            query: take_linear(t, "query")?,
            abias: take_linear(t, "abias")?,
        };
        if !matches!(net.ent_f, ENT_F | ENT_F_V5 | ENT_F_V4)
            || net.ent_in.inp != net.dim + net.ent_f
            || !matches!(net.glob_f, GLOB_F | GLOB_F_V5 | GLOB_F_V4 | GLOB_F_V3 | GLOB_F_V2 | GLOB_F_V1)
            || !matches!(net.act_f, ACT_F | ACT_F_V5 | ACT_F_V4)
            || net.act_in.inp != net.dim + net.act_f + ctx_d
        {
            return Err(format!("{name}: made for other features than this build's"));
        }
        Ok(net)
    }

    #[inline]
    fn embedding(&self, id: u32) -> &[f32] {
        let i = (id as usize).min(self.emb.len() / self.dim - 1);
        &self.emb[i * self.dim..(i + 1) * self.dim]
    }

    /// Runs the transformer encoder into `ws.norm` (shape `[1 + n_ents, d]`), returning `nt = 1 + n_ents`.
    fn run_tokens(&self, o: &Obs, ws: &mut TxWorkspace) -> usize {
        let n_ents = o.n_ents();
        let nt = 1 + n_ents;
        let d = self.d;
        ws.x.resize(nt * d, 0.0);
        // Row 0: global token (slice/pad to self.glob_f so v1..v5 models all work)
        let mut gbuf = [0f32; GLOB_F];
        let gn = self.glob_f.min(o.glob.len());
        gbuf[..gn].copy_from_slice(&o.glob[..gn]);
        self.glob_in.apply_act(&gbuf[..self.glob_f], &mut ws.tmp1, false, false);
        ws.x[..d].copy_from_slice(&ws.tmp1);
        // Rows 1..nt: entity tokens (when an Obs v2+ obs is fed to a legacy v1 glob_f=65 model, skip
        // graveyard/exile tokens that v1 never saw during training, while keeping legacy 65-glob parity fixtures exact)
        let v1_filter = self.glob_f == GLOB_F_V1 && o.glob.len() > GLOB_F_V1;
        let ent_stride = obs_ent_stride(o);
        let mut kept = 0usize;
        if n_ents > 0 {
            let ein = self.dim + self.ent_f;
            ws.ent_in_buf.clear();
            ws.ent_in_buf.reserve(n_ents * ein);
            for i in 0..n_ents {
                let ef = &o.ents[i * ent_stride..(i + 1) * ent_stride];
                if v1_filter && (ef[4] > 0.5 || ef[5] > 0.5) {
                    continue;
                }
                ws.ent_in_buf.extend_from_slice(self.embedding(o.ent_ids[i]));
                let take_e = self.ent_f.min(ef.len());
                ws.ent_in_buf.extend_from_slice(&ef[..take_e]);
                if take_e < self.ent_f {
                    ws.ent_in_buf.resize(ws.ent_in_buf.len() + (self.ent_f - take_e), 0.0);
                }
                kept += 1;
            }
            if kept > 0 {
                self.ent_in.matmul_rows(&ws.ent_in_buf, kept, &mut ws.tmp2, false, false, false);
                ws.x.resize((1 + kept) * d, 0.0);
                ws.x[d..(1 + kept) * d].copy_from_slice(&ws.tmp2);
            } else {
                ws.x.resize(d, 0.0);
            }
        }
        let nt = 1 + kept;
        ws.rel_offs.clear();
        ws.rel_edges.clear();
        let rel_stride = obs_rel_stride(o);
        let has_rel = if self.rel_bias.is_some()
            && o.ent_rel_idx.len() == n_ents * rel_stride
            && o.ent_rel_type.len() == n_ents * rel_stride
        {
            ws.rel_offs.resize(nt + 1, 0);
            let ne = n_ents.min(nt.saturating_sub(1));
            let max_rk = if self.ent_f >= ENT_F_V5 { rel_stride } else { 1 };
            for qi in 1..nt {
                let start_edges = ws.rel_edges.len();
                ws.rel_offs[qi] = start_edges as u32;
                let k_ent = qi - 1;
                if k_ent < ne {
                    for rk in 0..max_rk {
                        let rt = o.ent_rel_type[k_ent * rel_stride + rk] as usize;
                        if (1..=NUM_REL_TYPES).contains(&rt) {
                            let tgt = o.ent_rel_idx[k_ent * rel_stride + rk] as usize;
                            if tgt < ne {
                                let j_tok = (1 + tgt) as u16;
                                if max_rk == 1 || !ws.rel_edges[start_edges..].iter().any(|&(jt, _)| jt == j_tok) {
                                    ws.rel_edges.push((j_tok, (rt - 1) as u8));
                                }
                            }
                        }
                    }
                    for j_ent in 0..ne {
                        for rk in 0..max_rk {
                            let rt = o.ent_rel_type[j_ent * rel_stride + rk] as usize;
                            if (1..=NUM_REL_TYPES).contains(&rt)
                                && o.ent_rel_idx[j_ent * rel_stride + rk] as usize == k_ent
                            {
                                let j_tok = (1 + j_ent) as u16;
                                if max_rk == 1 || !ws.rel_edges[start_edges..].iter().any(|&(jt, _)| jt == j_tok) {
                                    ws.rel_edges.push((j_tok, (NUM_REL_TYPES + rt - 1) as u8));
                                }
                            }
                        }
                    }
                }
            }
            ws.rel_offs[nt] = ws.rel_edges.len() as u32;
            true
        } else {
            false
        };
        for b in &self.blocks {
            b.ln1.apply_rows(&ws.x, nt, &mut ws.norm);
            b.qkv.matmul_rows(&ws.norm, nt, &mut ws.qkv, false, false, false);
            let rel = if has_rel {
                self.rel_bias.as_deref().map(|rb| (ws.rel_offs.as_slice(), ws.rel_edges.as_slice(), rb))
            } else {
                None
            };
            attend_strided(
                &ws.qkv,
                3 * d,
                0,
                nt,
                &ws.qkv,
                3 * d,
                d,
                &ws.qkv,
                3 * d,
                2 * d,
                nt,
                d,
                self.heads,
                rel,
                &mut ws.att,
                &mut ws.scores,
            );
            b.out.matmul_rows(&ws.att, nt, &mut ws.x, false, false, true);
            b.ln2.apply_rows(&ws.x, nt, &mut ws.norm);
            b.ff1.matmul_rows(&ws.norm, nt, &mut ws.ff, true, self.gelu, false);
            b.ff2.matmul_rows(&ws.ff, nt, &mut ws.x, false, false, true);
        }
        self.ln_f.apply_rows(&ws.x, nt, &mut ws.norm);
        nt
    }

    /// Computes state `h` and value logit from final normed tokens in `ws.norm` (`[nt, d]`).
    fn run_head(&self, o: &Obs, nt: usize, ws: &mut TxWorkspace) -> (Vec<f32>, f32) {
        let d = self.d;
        let t = &ws.norm;
        let n_ents = nt - 1;
        ws.tmp1.resize(2 * d, 0.0);
        ws.tmp1[..d].copy_from_slice(&t[..d]);
        let mean = &mut ws.tmp1[d..2 * d];
        mean.fill(0.0);
        if n_ents > 0 {
            let inv = 1.0 / n_ents as f32;
            for i in 1..nt {
                let row = &t[i * d..(i + 1) * d];
                for (m, &r) in mean.iter_mut().zip(row) {
                    *m += r * inv;
                }
            }
        }
        let mut h = Vec::with_capacity(self.trunk1.out);
        self.trunk1.apply_act(&ws.tmp1, &mut h, true, self.gelu);
        let value = if let Some(vm) = &self.val_mlp {
            let vin = 3 * d + self.glob_f;
            ws.tmp2.resize(vin, 0.0);
            ws.tmp2[..2 * d].copy_from_slice(&ws.tmp1[..2 * d]);
            let mx = &mut ws.tmp2[2 * d..3 * d];
            if n_ents > 0 {
                mx.copy_from_slice(&t[d..2 * d]);
                for i in 2..nt {
                    let row = &t[i * d..(i + 1) * d];
                    for (m, &r) in mx.iter_mut().zip(row) {
                        if r > *m {
                            *m = r;
                        }
                    }
                }
            } else {
                mx.fill(0.0);
            }
            let gn = self.glob_f.min(o.glob.len());
            ws.tmp2[3 * d..3 * d + gn].copy_from_slice(&o.glob[..gn]);
            if gn < self.glob_f {
                ws.tmp2[3 * d + gn..vin].fill(0.0);
            }
            ws.tmp3.resize(vin, 0.0);
            vm.ln.apply_slice(&ws.tmp2, &mut ws.tmp3);
            vm.fc1.apply_act(&ws.tmp3, &mut ws.tmp1, true, self.gelu);
            vm.fc2.apply_act(&ws.tmp1, &mut ws.tmp2, false, false);
            if vm.fc2.out > 1 {
                let probs = softmax(&ws.tmp2[..vm.fc2.out], 1.0);
                let denom = (vm.fc2.out - 1) as f32;
                let mut mu = 0.0f32;
                for (i, &p) in probs.iter().enumerate() {
                    mu += p * (i as f32 / denom);
                }
                let mu_c = mu.clamp(1e-5, 1.0 - 1e-5);
                (mu_c / (1.0 - mu_c)).sln()
            } else {
                ws.tmp2[0]
            }
        } else {
            self.value.as_ref().unwrap().apply_act(&h, &mut ws.tmp2, false, false);
            ws.tmp2[0]
        };
        (h, value)
    }

    pub fn state(&self, o: &Obs) -> (Vec<f32>, f32) {
        TX_WS.with(|cell| {
            let mut guard = cell.borrow_mut();
            let ws = &mut *guard;
            let nt = self.run_tokens(o, ws);
            self.run_head(o, nt, ws)
        })
    }

    pub fn forward(&self, o: &Obs) -> Output {
        TX_WS.with(|cell| {
            let mut guard = cell.borrow_mut();
            let ws = &mut *guard;
            let nt = self.run_tokens(o, ws);
            let (h, value) = self.run_head(o, nt, ws);
            let na = o.n_acts();
            if na == 0 {
                return Output { logits: Vec::new(), value, h, act_q: Vec::new() };
            }
            let d = self.d;
            // Key/Value over all tokens
            self.act_kv.matmul_rows(&ws.norm, nt, &mut ws.act_kv, false, false, false);
            // Query from state h
            self.query.apply_act(&h, &mut ws.tmp1, false, false);
            // Action inputs (optionally concatenated with contextualized entity token `ws.norm[1 + act_ent_idx[i]]`)
            let n_ents = nt - 1;
            let act_stride = obs_act_stride(o);
            let ain = self.dim + self.act_f + if self.act_ent { d } else { 0 };
            ws.act_in_buf.resize(na * ain, 0.0);
            for i in 0..na {
                let dst = &mut ws.act_in_buf[i * ain..(i + 1) * ain];
                dst[..self.dim].copy_from_slice(self.embedding(o.act_ids[i]));
                let arow = &o.acts[i * act_stride..(i + 1) * act_stride];
                let take_a = self.act_f.min(arow.len());
                dst[self.dim..self.dim + take_a].copy_from_slice(&arow[..take_a]);
                if take_a < self.act_f {
                    dst[self.dim + take_a..self.dim + self.act_f].fill(0.0);
                }
                if self.act_ent {
                    let ei = o.act_ent_idx.get(i).copied().unwrap_or(NO_ENT) as usize;
                    let ctx = &mut dst[self.dim + self.act_f..];
                    if ei < n_ents {
                        ctx.copy_from_slice(&ws.norm[(1 + ei) * d..(2 + ei) * d]);
                    } else {
                        ctx.fill(0.0);
                    }
                }
            }
            self.act_in.matmul_rows(&ws.act_in_buf, na, &mut ws.act, false, false, false);
            self.act_ln.apply_rows(&ws.act, na, &mut ws.act_norm);
            self.act_q.matmul_rows(&ws.act_norm, na, &mut ws.act_q, false, false, false);
            attend_strided(
                &ws.act_q,
                d,
                0,
                na,
                &ws.act_kv,
                2 * d,
                0,
                &ws.act_kv,
                2 * d,
                d,
                nt,
                d,
                self.heads,
                None,
                &mut ws.act_att,
                &mut ws.scores,
            );
            self.act_o.matmul_rows(&ws.act_att, na, &mut ws.act, false, false, true);
            // Residual FFN: a = a + act(act_ff(a))
            self.act_ff.matmul_rows(&ws.act, na, &mut ws.act_norm, true, self.gelu, false);
            for (dst, &u) in ws.act.iter_mut().zip(&ws.act_norm) {
                *dst += u;
            }
            self.abias.matmul_rows(&ws.act, na, &mut ws.act_bias, false, false, false);
            let mut logits = Vec::with_capacity(na);
            for i in 0..na {
                logits.push(dot(&ws.tmp1, &ws.act[i * d..(i + 1) * d]) + ws.act_bias[i]);
            }
            Output { logits, value, h, act_q: Vec::new() }
        })
    }

    pub fn belief(&self, h: &[f32], cards: &[u32]) -> Vec<f32> {
        let mut q = Vec::new();
        self.belief.apply_act(h, &mut q, false, false);
        cards.iter().map(|c| dot(self.embedding(*c), &q)).collect()
    }

    pub fn threat(&self, h: &[f32]) -> [f32; BELIEF_META_F] {
        let mut out = [f32::NAN; BELIEF_META_F];
        if let Some(th) = &self.threat {
            let mut q = Vec::new();
            th.apply_act(h, &mut q, false, false);
            let n = out.len().min(q.len());
            out[..n].copy_from_slice(&q[..n]);
        }
        out
    }
}

struct BatchReplyState {
    rem: usize,
    failed: bool,
    outs: Vec<Output>,
}

type BatchSlot = Arc<(Mutex<BatchReplyState>, Condvar)>;

struct PrepackedObsV2 {
    ne: usize,
    na: usize,
    glob_f16: Vec<u8>,
    eids_le: Vec<u8>,
    ents_f16: Vec<u8>,
    eridx: Vec<u8>,
    ertyp: Vec<u8>,
    aids_le: Vec<u8>,
    acts_f16: Vec<u8>,
    aent: Vec<u8>,
}

enum ReqPayload {
    V2(PrepackedObsV2),
    V1(Obs),
}

struct PendingReq {
    n_acts: usize,
    payload: ReqPayload,
    need_h: bool,
    slot: BatchSlot,
    idx: usize,
}

struct InFlightItem {
    n_acts: usize,
    need_h: bool,
    slot: BatchSlot,
    idx: usize,
}

struct InFlightBatch {
    w_a: usize,
    items: Vec<InFlightItem>,
}

struct BatchQueue {
    reqs: Vec<PendingReq>,
    closed: bool,
}

enum RemoteStream {
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
}

impl RemoteStream {
    fn try_clone(&self) -> std::io::Result<Self> {
        match self {
            RemoteStream::Tcp(s) => Ok(RemoteStream::Tcp(s.try_clone()?)),
            #[cfg(unix)]
            RemoteStream::Unix(s) => Ok(RemoteStream::Unix(s.try_clone()?)),
        }
    }
}

impl Read for RemoteStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            RemoteStream::Tcp(s) => s.read(buf),
            #[cfg(unix)]
            RemoteStream::Unix(s) => s.read(buf),
        }
    }
}

impl Write for RemoteStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            RemoteStream::Tcp(s) => s.write(buf),
            #[cfg(unix)]
            RemoteStream::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            RemoteStream::Tcp(s) => s.flush(),
            #[cfg(unix)]
            RemoteStream::Unix(s) => s.flush(),
        }
    }
}

#[derive(Clone, Copy)]
struct WireFormat {
    proto_v2: bool,
    has_obsv5: bool,
    has_obsv6: bool,
    glob_f: usize,
    ent_f: usize,
    act_f: usize,
    rel_k: usize,
    max_e: usize,
}

#[inline(always)]
fn f16_fast(v: f32) -> u16 {
    let x = v.to_bits();
    if x == 0 {
        return 0;
    }
    let sign = ((x >> 16) & 0x8000) as u16;
    if (x & 0x7fff_ffff) == 0 {
        return sign;
    }
    let exp = ((x >> 23) & 0xff) as i32 - 112;
    let mant = x & 0x7f_ffff;
    if (1..31).contains(&exp) {
        let h = sign as u32 | ((exp as u32) << 10) | (mant >> 13);
        return (h + ((mant >> 12) & 1)) as u16;
    }
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (mant | 0x80_0000) >> (1 - exp);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    if (x & 0x7fff_ffff) > 0x7f80_0000 {
        0x7e00
    } else {
        sign | 0x7c00
    }
}

fn prepack_obs_v2(o: &Obs, wf: WireFormat) -> PrepackedObsV2 {
    let mut glob_f16 = vec![0u8; wf.glob_f * 2];
    for (k, &v) in o.glob.iter().take(wf.glob_f).enumerate() {
        glob_f16[k * 2..k * 2 + 2].copy_from_slice(&f16_fast(v).to_le_bytes());
    }
    let ne = o.n_ents().min(wf.max_e);
    let mut eids_le = vec![0u8; ne * 2];
    let mut ents_f16 = vec![0u8; ne * wf.ent_f * 2];
    let mut eridx = vec![NO_ENT; ne * wf.rel_k];
    let mut ertyp = vec![0u8; ne * wf.rel_k];
    if ne > 0 {
        let ent_stride = obs_ent_stride(o);
        let rel_stride = obs_rel_stride(o);
        for k in 0..ne {
            eids_le[k * 2..k * 2 + 2].copy_from_slice(&(o.ent_ids[k] as u16).to_le_bytes());
            let erow = &o.ents[k * ent_stride..(k + 1) * ent_stride];
            let take_e = wf.ent_f.min(erow.len());
            let dst = &mut ents_f16[k * wf.ent_f * 2..(k + 1) * wf.ent_f * 2];
            for (col, &v) in erow[..take_e].iter().enumerate() {
                dst[col * 2..col * 2 + 2].copy_from_slice(&f16_fast(v).to_le_bytes());
            }
        }
        if o.ent_rel_idx.len() >= ne * rel_stride && o.ent_rel_type.len() >= ne * rel_stride {
            let copy_rk = wf.rel_k.min(rel_stride);
            for e in 0..ne {
                for rk in 0..copy_rk {
                    let src = e * rel_stride + rk;
                    let ti = o.ent_rel_idx[src];
                    let tt = o.ent_rel_type[src];
                    if (ti as usize) < ne && tt != 0 {
                        let dst = e * wf.rel_k + rk;
                        eridx[dst] = ti;
                        ertyp[dst] = tt;
                    }
                }
            }
        }
    }
    let na = o.n_acts();
    let mut aids_le = vec![0u8; na * 2];
    let mut acts_f16 = vec![0u8; na * wf.act_f * 2];
    let mut aent = vec![NO_ENT; na];
    if na > 0 {
        let act_stride = obs_act_stride(o);
        for k in 0..na {
            aids_le[k * 2..k * 2 + 2].copy_from_slice(&(o.act_ids[k] as u16).to_le_bytes());
            let arow = &o.acts[k * act_stride..(k + 1) * act_stride];
            let take_a = wf.act_f.min(arow.len());
            let dst = &mut acts_f16[k * wf.act_f * 2..(k + 1) * wf.act_f * 2];
            for (col, &v) in arow[..take_a].iter().enumerate() {
                dst[col * 2..col * 2 + 2].copy_from_slice(&f16_fast(v).to_le_bytes());
            }
        }
        for k in 0..na.min(o.act_ent_idx.len()) {
            let ae = o.act_ent_idx[k];
            if (ae as usize) < ne {
                aent[k] = ae;
            }
        }
    }
    PrepackedObsV2 { ne, na, glob_f16, eids_le, ents_f16, eridx, ertyp, aids_le, acts_f16, aent }
}

/// Full-duplex pipelined client (`tcp://host:port` or `unix:///path/to.sock`) for `rust/rl/infer_server.py`.
pub struct RemoteNet {
    pub name: String,
    queue: Arc<(Mutex<BatchQueue>, Condvar)>,
    poisoned: Arc<AtomicBool>,
    has_wait: bool,
    wire: WireFormat,
    buckets: usize,
    emb: Vec<f32>,
    dim: usize,
    belief: Option<Linear>,
    threat: Option<Linear>,
}

impl Drop for RemoteNet {
    fn drop(&mut self) {
        let (lock, cv) = &*self.queue;
        if let Ok(mut g) = lock.lock() {
            g.closed = true;
            cv.notify_all();
        }
    }
}

impl std::fmt::Debug for RemoteNet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteNet").field("name", &self.name).field("dim", &self.dim).finish()
    }
}

fn read_u32(s: &mut impl Read) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    s.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_f32s(s: &mut impl Read, n: usize) -> std::io::Result<Vec<f32>> {
    let mut bytes = vec![0u8; n * 4];
    s.read_exact(&mut bytes)?;
    Ok(bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect())
}

#[inline]
fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = ((bits >> 10) & 0x1f) as i32;
    let mant = (bits & 0x03ff) as u32;
    if exp == 0 {
        if mant == 0 {
            return f32::from_bits(sign);
        }
        let mut m = mant;
        let mut e = -14i32;
        while (m & 0x0400) == 0 {
            m <<= 1;
            e -= 1;
        }
        m &= 0x03ff;
        let f_exp = ((e + 127) as u32) << 23;
        return f32::from_bits(sign | f_exp | (m << 13));
    }
    if exp == 31 {
        return f32::from_bits(sign | 0x7f80_0000 | (mant << 13));
    }
    let f_exp = ((exp - 15 + 127) as u32) << 23;
    f32::from_bits(sign | f_exp | (mant << 13))
}

fn complete_slot(slot: &BatchSlot, idx: usize, out: Output) {
    let (rlock, rcv) = &**slot;
    let mut st = rlock.lock().unwrap();
    if idx < st.outs.len() {
        st.outs[idx] = out;
    }
    st.rem = st.rem.saturating_sub(1);
    let done = st.rem == 0;
    drop(st);
    if done {
        rcv.notify_one();
    }
}

fn fail_reply(slot: &BatchSlot, idx: usize, n_acts: usize, need_h: bool, trunk: usize) {
    let (rlock, rcv) = &**slot;
    let mut st = rlock.lock().unwrap();
    st.failed = true;
    if idx < st.outs.len() {
        st.outs[idx] = Output {
            logits: vec![0.0; n_acts],
            value: 0.0,
            h: if need_h { vec![0.0; trunk] } else { Vec::new() },
            act_q: Vec::new(),
        };
    }
    st.rem = st.rem.saturating_sub(1);
    let done = st.rem == 0;
    drop(st);
    if done {
        rcv.notify_one();
    }
}

impl RemoteNet {
    pub fn connect(url: &str) -> Result<RemoteNet, String> {
        let mut stream = if let Some(addr) = url.strip_prefix("tcp://") {
            let s = TcpStream::connect(addr).map_err(|e| format!("{url}: {e}"))?;
            s.set_nodelay(true).ok();
            RemoteStream::Tcp(s)
        } else if let Some(sock_path) = url.strip_prefix("unix://").or_else(|| url.strip_prefix("unix:")) {
            #[cfg(unix)]
            {
                let s = std::os::unix::net::UnixStream::connect(sock_path).map_err(|e| format!("{url}: {e}"))?;
                RemoteStream::Unix(s)
            }
            #[cfg(not(unix))]
            {
                let _ = sock_path;
                return Err(format!("{url}: unix domain sockets require a Unix OS"));
            }
        } else {
            return Err("expected tcp://host:port or unix:///path/to.sock".to_string());
        };

        let dim = read_u32(&mut stream).map_err(|e| format!("{url} handshake: {e}"))? as usize;
        let buckets = read_u32(&mut stream).map_err(|e| format!("{url} handshake: {e}"))? as usize;
        let trunk = read_u32(&mut stream).map_err(|e| format!("{url} handshake: {e}"))? as usize;
        let mut has_b = [0u8; 1];
        stream.read_exact(&mut has_b).map_err(|e| format!("{url} handshake: {e}"))?;
        let proto_v2 = (has_b[0] & 0x80) != 0;
        let has_act_q = proto_v2 && (has_b[0] & 4) != 0;
        let has_obsv6 = proto_v2 && (has_b[0] & 0x10) != 0;
        let has_obsv5 = proto_v2 && ((has_b[0] & 0x08) != 0 || has_obsv6);
        let wire = WireFormat {
            proto_v2,
            has_obsv5,
            has_obsv6,
            glob_f: if has_obsv6 {
                GLOB_F
            } else if has_obsv5 {
                GLOB_F_V5
            } else {
                GLOB_F_V4
            },
            ent_f: if has_obsv6 {
                ENT_F
            } else if has_obsv5 {
                ENT_F_V5
            } else {
                ENT_F_V4
            },
            act_f: if has_obsv6 {
                ACT_F
            } else if has_obsv5 {
                ACT_F_V5
            } else {
                ACT_F_V4
            },
            rel_k: if has_obsv5 { REL_K } else { 1 },
            max_e: if has_obsv5 { MAX_ENT } else { MAX_ENT_V4 },
        };
        let (emb, belief) = if (has_b[0] & 1) != 0 {
            let emb = read_f32s(&mut stream, buckets * dim).map_err(|e| format!("{url} emb: {e}"))?;
            let bw = read_f32s(&mut stream, dim * trunk).map_err(|e| format!("{url} bw: {e}"))?;
            let bb = read_f32s(&mut stream, dim).map_err(|e| format!("{url} bb: {e}"))?;
            (emb, Some(Linear::new(bw, bb, dim, trunk)))
        } else {
            (Vec::new(), None)
        };
        let threat = if (has_b[0] & 2) != 0 {
            let tf = if has_obsv6 { BELIEF_META_F } else { BELIEF_META_F_V5 };
            let tw = read_f32s(&mut stream, tf * trunk).map_err(|e| format!("{url} tw: {e}"))?;
            let tb = read_f32s(&mut stream, tf).map_err(|e| format!("{url} tb: {e}"))?;
            Some(Linear::new(tw, tb, tf, trunk))
        } else {
            None
        };

        let mut read_stream = stream.try_clone().map_err(|e| format!("{url} clone: {e}"))?;
        let queue = Arc::new((Mutex::new(BatchQueue { reqs: Vec::new(), closed: false }), Condvar::new()));
        let poisoned = Arc::new(AtomicBool::new(false));
        let inflight: Arc<Mutex<HashMap<u32, InFlightBatch>>> = Arc::new(Mutex::new(HashMap::new()));
        let max_batch: usize =
            std::env::var("PLAYMAT_GPU_BATCH").ok().and_then(|v| v.parse().ok()).unwrap_or(512).max(1);
        let wait_us: u64 = std::env::var("PLAYMAT_GPU_WAIT_US").ok().and_then(|v| v.parse().ok()).unwrap_or(0);

        // Reader thread: receives completed GPU batches out of the full-duplex socket.
        let q_reader = Arc::clone(&queue);
        let inf_reader = Arc::clone(&inflight);
        let pois_reader = Arc::clone(&poisoned);
        std::thread::spawn(move || {
            let mut resp_buf = Vec::<u8>::with_capacity(1 << 18);
            loop {
                let (req_id, rb, rtrunk) = if proto_v2 {
                    let Ok(id) = read_u32(&mut read_stream) else { break };
                    let Ok(b) = read_u32(&mut read_stream) else { break };
                    let Ok(rt) = read_u32(&mut read_stream) else { break };
                    (id, b as usize, rt as usize)
                } else {
                    let Ok(b) = read_u32(&mut read_stream) else { break };
                    let Ok(rt) = read_u32(&mut read_stream) else { break };
                    (1u32, b as usize, rt as usize)
                };
                let entry = inf_reader.lock().unwrap().remove(&req_id);
                let Some(batch) = entry else { break };
                let b = batch.items.len();
                debug_assert_eq!(rb, b);
                let w_a = batch.w_a;
                let v_bytes = b * 4;
                let l_bytes = b * w_a * 4;
                let aq_bytes = if has_act_q { b * w_a * 2 } else { 0 };
                let h_bytes = b * rtrunk * 4;
                let need = v_bytes + l_bytes + aq_bytes + h_bytes;
                resp_buf.resize(need, 0);
                if read_stream.read_exact(&mut resp_buf).is_err() {
                    pois_reader.store(true, Ordering::SeqCst);
                    for it in batch.items {
                        fail_reply(&it.slot, it.idx, it.n_acts, it.need_h, trunk);
                    }
                    break;
                }
                let vs = resp_buf[..v_bytes].as_chunks::<4>().0;
                let all_logits = resp_buf[v_bytes..v_bytes + l_bytes].as_chunks::<4>().0;
                let all_aq = resp_buf[v_bytes + l_bytes..v_bytes + l_bytes + aq_bytes].as_chunks::<2>().0;
                let all_h = resp_buf[v_bytes + l_bytes + aq_bytes..].as_chunks::<4>().0;
                for (i, it) in batch.items.into_iter().enumerate() {
                    let na = it.n_acts.min(w_a);
                    let mut logits = Vec::with_capacity(na);
                    for c in &all_logits[i * w_a..i * w_a + na] {
                        logits.push(f32::from_le_bytes(*c));
                    }
                    let act_q = if has_act_q {
                        let mut qv = Vec::with_capacity(na);
                        for c in &all_aq[i * w_a..i * w_a + na] {
                            qv.push(f16_to_f32(u16::from_le_bytes(*c)));
                        }
                        qv
                    } else {
                        Vec::new()
                    };
                    let h = if it.need_h && rtrunk > 0 {
                        let mut hv = Vec::with_capacity(rtrunk);
                        for c in &all_h[i * rtrunk..(i + 1) * rtrunk] {
                            hv.push(f32::from_le_bytes(*c));
                        }
                        hv
                    } else {
                        Vec::new()
                    };
                    let value = f32::from_le_bytes(vs[i]);
                    complete_slot(&it.slot, it.idx, Output { logits, value, h, act_q });
                }
            }
            // Connection closed: mark queue closed and wake any in-flight or queued callers with `st.failed = true`.
            let (lock, cv) = &*q_reader;
            let leftover_q = {
                let mut g = lock.lock().unwrap();
                g.closed = true;
                cv.notify_all();
                std::mem::take(&mut g.reqs)
            };
            let leftover_inf: Vec<InFlightBatch> = inf_reader.lock().unwrap().drain().map(|(_, v)| v).collect();
            if !leftover_q.is_empty() || !leftover_inf.is_empty() {
                pois_reader.store(true, Ordering::SeqCst);
            }
            for r in leftover_q {
                fail_reply(&r.slot, r.idx, r.n_acts, r.need_h, trunk);
            }
            for b in leftover_inf {
                for it in b.items {
                    fail_reply(&it.slot, it.idx, it.n_acts, it.need_h, trunk);
                }
            }
        });

        // Writer thread: drains up to `max_batch = 512` concurrent Rayon thread items at once and streams immediately
        // over the full-duplex socket so `infer_server.py` coalesces all concurrent waves into B=128..512 superbatches.
        let q_writer = Arc::clone(&queue);
        let inf_writer = Arc::clone(&inflight);
        let pois_writer = Arc::clone(&poisoned);
        std::thread::spawn(move || {
            let mut payload = Vec::<u8>::with_capacity(1 << 20);
            let mut next_req_id = 1u32;
            loop {
                let batch = {
                    let (lock, cv) = &*q_writer;
                    let mut g = lock.lock().unwrap();
                    while g.reqs.is_empty() && !g.closed {
                        g = cv.wait(g).unwrap();
                    }
                    if g.reqs.is_empty() && g.closed {
                        let eof_hdr = if proto_v2 { &[0u8; 16][..] } else { &[0u8; 12][..] };
                        let _ = stream.write_all(eof_hdr);
                        break;
                    }
                    if g.reqs.len() < max_batch && wait_us > 0 {
                        let deadline = Instant::now() + Duration::from_micros(wait_us);
                        while g.reqs.len() < max_batch && !g.closed {
                            let rem = deadline.saturating_duration_since(Instant::now());
                            if rem.is_zero() {
                                break;
                            }
                            let (ng, to) = cv.wait_timeout(g, rem).unwrap();
                            g = ng;
                            if to.timed_out() {
                                break;
                            }
                        }
                    }
                    let take = g.reqs.len().min(max_batch);
                    g.reqs.drain(..take).collect::<Vec<_>>()
                };

                let wire_glob_f = wire.glob_f;
                let wire_ent_f = wire.ent_f;
                let wire_act_f = wire.act_f;
                let wire_rel_k = wire.rel_k;
                let wire_max_e = wire.max_e;

                let b = batch.len();
                let max_e = batch
                    .iter()
                    .map(|r| match &r.payload {
                        ReqPayload::V2(p) => p.ne,
                        ReqPayload::V1(o) => o.n_ents().min(wire_max_e),
                    })
                    .max()
                    .unwrap_or(0);
                let max_a = batch.iter().map(|r| r.n_acts).max().unwrap_or(0);
                let (w_e, w_a) = if wire.has_obsv5 {
                    (((max_e + 1).div_ceil(8) * 8 - 1), max_a.div_ceil(8) * 8)
                } else {
                    ((max_e.div_ceil(8) * 8).max(8).min(wire_max_e), (max_a.div_ceil(4) * 4).max(4))
                };
                let need_h = batch.iter().any(|r| r.need_h);
                let req_id = if proto_v2 {
                    let id = next_req_id;
                    next_req_id = next_req_id.wrapping_add(1);
                    if next_req_id == 0 {
                        next_req_id = 1;
                    }
                    id
                } else {
                    1u32
                };

                let elem_bytes = if proto_v2 { 2 } else { 4 };
                let hdr_bytes = if proto_v2 { 16 } else { 12 };
                let glob_bytes = b * wire_glob_f * elem_bytes;
                let eids_bytes = b * w_e * 2;
                let ents_bytes = b * w_e * wire_ent_f * elem_bytes;
                let em_bytes = b * w_e;
                let eridx_bytes = b * w_e * wire_rel_k;
                let ertyp_bytes = b * w_e * wire_rel_k;
                let aids_bytes = b * w_a * 2;
                let acts_bytes = b * w_a * wire_act_f * elem_bytes;
                let am_bytes = b * w_a;
                let aent_bytes = b * w_a;
                let total_bytes = hdr_bytes
                    + glob_bytes
                    + eids_bytes
                    + ents_bytes
                    + em_bytes
                    + eridx_bytes
                    + ertyp_bytes
                    + aids_bytes
                    + acts_bytes
                    + am_bytes
                    + aent_bytes;
                payload.clear();
                payload.resize(total_bytes, 0);
                if proto_v2 {
                    payload[0..4].copy_from_slice(&req_id.to_le_bytes());
                    payload[4..8].copy_from_slice(&(b as u32).to_le_bytes());
                    payload[8..10].copy_from_slice(&(w_e as u16).to_le_bytes());
                    payload[10..12].copy_from_slice(&(w_a as u16).to_le_bytes());
                    payload[12] = u8::from(need_h);
                } else {
                    payload[0..4].copy_from_slice(&(b as u32).to_le_bytes());
                    payload[4..8].copy_from_slice(&(w_e as u32).to_le_bytes());
                    payload[8..12].copy_from_slice(&(w_a as u32).to_le_bytes());
                }

                let o_glob = hdr_bytes;
                let o_eids = o_glob + glob_bytes;
                let o_ents = o_eids + eids_bytes;
                let o_em = o_ents + ents_bytes;
                let o_eridx = o_em + em_bytes;
                let o_ertyp = o_eridx + eridx_bytes;
                let o_aids = o_ertyp + ertyp_bytes;
                let o_acts = o_aids + aids_bytes;
                let o_am = o_acts + acts_bytes;
                let o_aent = o_am + am_bytes;
                payload[o_eridx..o_eridx + eridx_bytes].fill(NO_ENT);
                payload[o_aent..o_aent + aent_bytes].fill(NO_ENT);

                let mut items = Vec::with_capacity(b);
                for (i, req) in batch.into_iter().enumerate() {
                    match req.payload {
                        ReqPayload::V2(p) => {
                            payload[o_glob + i * wire_glob_f * 2..o_glob + (i + 1) * wire_glob_f * 2]
                                .copy_from_slice(&p.glob_f16);
                            let ne = p.ne.min(w_e);
                            if ne > 0 {
                                let id_base = o_eids + i * w_e * 2;
                                payload[id_base..id_base + ne * 2].copy_from_slice(&p.eids_le[..ne * 2]);
                                let ef_base = o_ents + i * w_e * wire_ent_f * 2;
                                let ef_len = ne * wire_ent_f * 2;
                                payload[ef_base..ef_base + ef_len].copy_from_slice(&p.ents_f16[..ef_len]);
                                let em_base = o_em + i * w_e;
                                payload[em_base..em_base + ne].fill(1);
                                let er_base = i * w_e * wire_rel_k;
                                let er_len = ne * wire_rel_k;
                                payload[o_eridx + er_base..o_eridx + er_base + er_len]
                                    .copy_from_slice(&p.eridx[..er_len]);
                                payload[o_ertyp + er_base..o_ertyp + er_base + er_len]
                                    .copy_from_slice(&p.ertyp[..er_len]);
                            }
                            let na = p.na.min(w_a);
                            if na > 0 {
                                let id_base = o_aids + i * w_a * 2;
                                payload[id_base..id_base + na * 2].copy_from_slice(&p.aids_le[..na * 2]);
                                let af_base = o_acts + i * w_a * wire_act_f * 2;
                                let af_len = na * wire_act_f * 2;
                                payload[af_base..af_base + af_len].copy_from_slice(&p.acts_f16[..af_len]);
                                let am_base = o_am + i * w_a;
                                payload[am_base..am_base + na].fill(1);
                                let ae_base = o_aent + i * w_a;
                                payload[ae_base..ae_base + na].copy_from_slice(&p.aent[..na]);
                            }
                        }
                        ReqPayload::V1(o) => {
                            let gd = &mut payload[o_glob + i * wire_glob_f * 4..o_glob + (i + 1) * wire_glob_f * 4];
                            for (k, &v) in o.glob.iter().take(wire_glob_f).enumerate() {
                                gd[k * 4..(k + 1) * 4].copy_from_slice(&v.to_le_bytes());
                            }
                            let ne = o.n_ents().min(w_e);
                            if ne > 0 {
                                let ent_stride = obs_ent_stride(&o);
                                let rel_stride = obs_rel_stride(&o);
                                let id_base = o_eids + i * w_e * 2;
                                for k in 0..ne {
                                    payload[id_base + k * 2..id_base + k * 2 + 2]
                                        .copy_from_slice(&(o.ent_ids[k] as u16).to_le_bytes());
                                    let erow = &o.ents[k * ent_stride..(k + 1) * ent_stride];
                                    let take_e = wire_ent_f.min(erow.len());
                                    let ef_base = o_ents + (i * w_e + k) * wire_ent_f * 4;
                                    for (col, &v) in erow[..take_e].iter().enumerate() {
                                        payload[ef_base + col * 4..ef_base + col * 4 + 4]
                                            .copy_from_slice(&v.to_le_bytes());
                                    }
                                }
                                let em_base = o_em + i * w_e;
                                payload[em_base..em_base + ne].fill(1);
                                if o.ent_rel_idx.len() >= ne * rel_stride && o.ent_rel_type.len() >= ne * rel_stride {
                                    let copy_rk = wire_rel_k.min(rel_stride);
                                    for e in 0..ne {
                                        for rk in 0..copy_rk {
                                            let src = e * rel_stride + rk;
                                            let ti = o.ent_rel_idx[src];
                                            let tt = o.ent_rel_type[src];
                                            if (ti as usize) < ne && tt != 0 {
                                                let dst = (i * w_e + e) * wire_rel_k + rk;
                                                payload[o_eridx + dst] = ti;
                                                payload[o_ertyp + dst] = tt;
                                            }
                                        }
                                    }
                                }
                            }
                            let na = o.n_acts().min(w_a);
                            if na > 0 {
                                let act_stride = obs_act_stride(&o);
                                let id_base = o_aids + i * w_a * 2;
                                for k in 0..na {
                                    payload[id_base + k * 2..id_base + k * 2 + 2]
                                        .copy_from_slice(&(o.act_ids[k] as u16).to_le_bytes());
                                    let arow = &o.acts[k * act_stride..(k + 1) * act_stride];
                                    let take_a = wire_act_f.min(arow.len());
                                    let af_base = o_acts + (i * w_a + k) * wire_act_f * 4;
                                    for (col, &v) in arow[..take_a].iter().enumerate() {
                                        payload[af_base + col * 4..af_base + col * 4 + 4]
                                            .copy_from_slice(&v.to_le_bytes());
                                    }
                                }
                                let am_base = o_am + i * w_a;
                                payload[am_base..am_base + na].fill(1);
                                for k in 0..na.min(o.act_ent_idx.len()) {
                                    let ae = o.act_ent_idx[k];
                                    if (ae as usize) < ne {
                                        payload[o_aent + i * w_a + k] = ae;
                                    }
                                }
                            }
                        }
                    }
                    items.push(InFlightItem { n_acts: req.n_acts, need_h: req.need_h, slot: req.slot, idx: req.idx });
                }

                inf_writer.lock().unwrap().insert(req_id, InFlightBatch { w_a, items });
                if stream.write_all(&payload).is_err() {
                    pois_writer.store(true, Ordering::SeqCst);
                    if let Ok(mut g) = q_writer.0.lock() {
                        g.closed = true;
                        q_writer.1.notify_all();
                    }
                    if let Some(failed_b) = inf_writer.lock().unwrap().remove(&req_id) {
                        for it in failed_b.items {
                            fail_reply(&it.slot, it.idx, it.n_acts, it.need_h, trunk);
                        }
                    }
                    break;
                }
            }
        });

        Ok(RemoteNet {
            name: url.to_string(),
            queue,
            poisoned,
            has_wait: wait_us > 0,
            wire,
            buckets: buckets.max(obs::BUCKETS as usize),
            emb,
            dim,
            belief,
            threat,
        })
    }

    /// Whether this remote socket has closed or encountered a broken pipe/EOF.
    #[inline]
    pub fn is_closed(&self) -> bool {
        self.poisoned.load(Ordering::SeqCst) || self.queue.0.lock().map_or(true, |g| g.closed)
    }

    /// Whether this remote socket dropped unexpectedly without an intentional `Drop`.
    #[inline]
    pub fn is_poisoned(&self) -> bool {
        self.poisoned.load(Ordering::SeqCst)
    }

    /// Whether the connected remote server negotiated Protocol v2 `Obs-v5` or `Obs-v6` wire tensors (`flags & 0x18`).
    #[inline]
    pub fn is_obsv5(&self) -> bool {
        self.wire.has_obsv5
    }

    /// Whether the connected remote server negotiated Protocol v2 `Obs-v6` wire tensors (`flags & 0x10`).
    #[inline]
    pub fn is_obsv6(&self) -> bool {
        self.wire.has_obsv6
    }

    #[inline]
    fn make_req_payload(&self, o: &Obs) -> ReqPayload {
        if self.wire.proto_v2 {
            ReqPayload::V2(prepack_obs_v2(o, self.wire))
        } else {
            ReqPayload::V1(o.clone())
        }
    }

    fn submit_one(&self, o: &Obs, need_h: bool) -> Output {
        let n_acts = o.n_acts();
        let req_payload = self.make_req_payload(o);
        let slot: BatchSlot = Arc::new((
            Mutex::new(BatchReplyState { rem: 1, failed: false, outs: vec![Output::default()] }),
            Condvar::new(),
        ));
        {
            let (lock, cv) = &*self.queue;
            let mut g = lock.lock().unwrap();
            if g.closed {
                self.poisoned.store(true, Ordering::SeqCst);
                drop(g);
                panic!("RemoteNet {}: inference connection is closed", self.name);
            }
            let notify = g.reqs.is_empty() || self.has_wait;
            g.reqs.push(PendingReq { n_acts, payload: req_payload, need_h, slot: Arc::clone(&slot), idx: 0 });
            if notify {
                cv.notify_one();
            }
        }
        let (rlock, rcv) = &*slot;
        let mut st = rlock.lock().unwrap();
        while st.rem > 0 {
            st = rcv.wait(st).unwrap();
        }
        if st.failed {
            self.poisoned.store(true, Ordering::SeqCst);
            drop(st);
            panic!("RemoteNet {}: inference connection disconnected mid-request", self.name);
        }
        st.outs.pop().unwrap_or_default()
    }

    pub fn forward(&self, o: &Obs) -> Output {
        self.submit_one(o, true)
    }

    /// Evaluates one observation with `need_h = false` (omits `trunk` state vector `h` on the wire).
    pub fn forward_no_h(&self, o: &Obs) -> Output {
        self.submit_one(o, false)
    }

    /// Pre-packs `f16` wire slices on the caller Rayon worker thread outside the queue mutex and appends the wave
    /// in O(1) under one shared `BatchSlot` so the single writer thread only performs contiguous `memcpy` + socket write.
    pub fn forward_batch(&self, obs: &[Obs]) -> Vec<Output> {
        if obs.is_empty() {
            return Vec::new();
        }
        if obs.len() == 1 {
            return vec![self.submit_one(&obs[0], false)];
        }
        let n = obs.len();
        let slot: BatchSlot = Arc::new((
            Mutex::new(BatchReplyState { rem: n, failed: false, outs: vec![Output::default(); n] }),
            Condvar::new(),
        ));
        let mut local_reqs: Vec<PendingReq> = obs
            .iter()
            .enumerate()
            .map(|(i, o)| PendingReq {
                n_acts: o.n_acts(),
                payload: self.make_req_payload(o),
                need_h: false,
                slot: Arc::clone(&slot),
                idx: i,
            })
            .collect();
        {
            let (lock, cv) = &*self.queue;
            let mut g = lock.lock().unwrap();
            if g.closed {
                self.poisoned.store(true, Ordering::SeqCst);
                drop(g);
                panic!("RemoteNet {}: inference connection is closed", self.name);
            }
            let notify = g.reqs.is_empty() || self.has_wait;
            g.reqs.append(&mut local_reqs);
            if notify {
                cv.notify_one();
            }
        }
        let (rlock, rcv) = &*slot;
        let mut st = rlock.lock().unwrap();
        while st.rem > 0 {
            st = rcv.wait(st).unwrap();
        }
        if st.failed {
            self.poisoned.store(true, Ordering::SeqCst);
            drop(st);
            panic!("RemoteNet {}: inference connection disconnected mid-batch", self.name);
        }
        std::mem::take(&mut st.outs)
    }

    pub fn state(&self, o: &Obs) -> (Vec<f32>, f32) {
        let out = self.forward(o);
        (out.h, out.value)
    }

    pub fn belief(&self, h: &[f32], cards: &[u32]) -> Vec<f32> {
        let Some(bl) = &self.belief else { return vec![0.0; cards.len()] };
        let mut q = Vec::new();
        bl.apply(h, &mut q, false);
        let n_emb = self.emb.len() / self.dim.max(1);
        cards
            .iter()
            .map(|c| {
                let i = (*c as usize).min(n_emb.saturating_sub(1));
                dot(&self.emb[i * self.dim..(i + 1) * self.dim], &q)
            })
            .collect()
    }

    pub fn threat(&self, h: &[f32]) -> [f32; BELIEF_META_F] {
        let mut out = [f32::NAN; BELIEF_META_F];
        if let Some(th) = &self.threat {
            let mut q = Vec::new();
            th.apply_act(h, &mut q, false, false);
            let n = out.len().min(q.len());
            out[..n].copy_from_slice(&q[..n]);
        }
        out
    }
}

/// A `.pmweb` quantized / native-precision browser & CPU neural model (`Rel-Tx`, `TxV2`, `TxV3`).
#[derive(Clone, Debug)]
pub struct PmWebNet {
    pub name: String,
    pub model: playmat_infer::PmWebModel,
}

#[derive(Default)]
struct PmWebScratch {
    ws: playmat_infer::Workspace,
    rel_idx: Vec<i32>,
    rel_type: Vec<i32>,
    act_ent: Vec<i32>,
}

thread_local! {
    static PMWEB_SCRATCH: RefCell<PmWebScratch> = RefCell::new(PmWebScratch::default());
}

impl PmWebNet {
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let model = playmat_infer::PmWebModel::from_bytes(bytes)?;
        Ok(Self { name: name.to_string(), model })
    }

    pub fn forward(&self, o: &Obs) -> Output {
        PMWEB_SCRATCH.with(|cell| {
            let mut sc = cell.borrow_mut();
            let ent_stride = obs_ent_stride(o);
            let act_stride = obs_act_stride(o);
            let rel_k = obs_rel_stride(o);
            sc.rel_idx.clear();
            sc.rel_idx.extend(o.ent_rel_idx.iter().map(|&v| if v == NO_ENT { -1 } else { v as i32 }));
            sc.rel_type.clear();
            sc.rel_type.extend(o.ent_rel_type.iter().map(|&v| v as i32));
            sc.act_ent.clear();
            sc.act_ent.extend(o.act_ent_idx.iter().map(|&v| if v == NO_ENT { -1 } else { v as i32 }));

            let PmWebScratch { ws, rel_idx, rel_type, act_ent } = &mut *sc;
            let sample = playmat_infer::SampleInput {
                glob: &o.glob,
                ent_ids: &o.ent_ids,
                ents: &o.ents,
                ent_stride,
                ent_rel_idx: rel_idx,
                ent_rel_type: rel_type,
                rel_k,
                act_ids: &o.act_ids,
                acts: &o.acts,
                act_stride,
                act_ent_idx: act_ent,
            };
            let out = self.model.eval_sample(&sample, ws);
            Output { logits: out.logits, value: out.value_logit, h: out.trunk_h, act_q: out.act_q }
        })
    }

    pub fn state(&self, o: &Obs) -> (Vec<f32>, f32) {
        let out = self.forward(o);
        (out.h, out.value)
    }

    pub fn belief(&self, h: &[f32], cards: &[u32]) -> Vec<f32> {
        PMWEB_SCRATCH.with(|cell| {
            let mut sc = cell.borrow_mut();
            self.model.belief(h, cards, &mut sc.ws)
        })
    }

    pub fn threat(&self, h: &[f32]) -> [f32; BELIEF_META_F] {
        let mut out = [f32::NAN; BELIEF_META_F];
        let raw = PMWEB_SCRATCH.with(|cell| {
            let mut sc = cell.borrow_mut();
            self.model.threat(h, &mut sc.ws)
        });
        let n = out.len().min(raw.len());
        out[..n].copy_from_slice(&raw[..n]);
        out
    }
}

/// Custom pluggable neural evaluator (used by remote browser AI bridges and async WebGPU batch runners).
pub trait CustomNet: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &str;
    fn buckets(&self) -> usize;
    fn forward_batch(&self, obs: &[Obs], need_h: bool) -> Vec<Output>;
    fn has_belief(&self) -> bool {
        false
    }
    fn belief(&self, _h: &[f32], cards: &[u32]) -> Vec<f32> {
        vec![0.0; cards.len()]
    }
    fn has_threat(&self) -> bool {
        false
    }
    fn threat(&self, _h: &[f32]) -> [f32; BELIEF_META_F] {
        [f32::NAN; BELIEF_META_F]
    }
}

/// A network: the first, pooled one, the transformer, a `.pmweb` bundle, a custom evaluator, or a remote server (`tcp://...`)
// `Tx` is large, but a game holds one `Arc<Net>`, so boxing it buys nothing
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Net {
    Mlp(Mlp),
    Tx(Tx),
    PmWeb(Arc<PmWebNet>),
    Custom(Arc<dyn CustomNet>),
    Remote(Arc<RemoteNet>),
}

impl Net {
    /// Reads a `.pmnet` or `.pmweb` file's bytes (auto-detects `PMWB` magic for `.pmweb`)
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Net, String> {
        if bytes.starts_with(playmat_infer::PMWEB_MAGIC) {
            return Ok(Net::PmWeb(Arc::new(PmWebNet::parse(name, bytes)?)));
        }
        let (header, _) = read(bytes)?;
        if header["arch"].as_str() == Some("tx") {
            Ok(Net::Tx(Tx::parse(name, bytes)?))
        } else {
            Ok(Net::Mlp(Mlp::parse(name, bytes)?))
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Net::Mlp(n) => &n.name,
            Net::Tx(n) => &n.name,
            Net::PmWeb(n) => &n.name,
            Net::Custom(n) => n.name(),
            Net::Remote(n) => &n.name,
        }
    }

    /// Card-embedding vocabulary size (`4096` for Phase 5/6 `.pmnet` & servers, `32768` for Phase 7 `TxV2` servers)
    #[inline]
    pub fn buckets(&self) -> usize {
        match self {
            Net::Mlp(n) => (n.emb.len() / n.dim.max(1)).max(obs::BUCKETS as usize),
            Net::Tx(n) => (n.emb.len() / n.dim.max(1)).max(obs::BUCKETS as usize),
            Net::PmWeb(n) => n.model.buckets().max(obs::BUCKETS as usize),
            Net::Custom(n) => n.buckets().max(obs::BUCKETS as usize),
            Net::Remote(n) => n.buckets.max(obs::BUCKETS as usize),
        }
    }

    /// The state `h` and the value
    pub fn state(&self, o: &Obs) -> (Vec<f32>, f32) {
        match self {
            Net::Mlp(n) => n.state(o),
            Net::Tx(n) => n.state(o),
            Net::PmWeb(n) => n.state(o),
            Net::Custom(n) => {
                let out = n.forward_batch(std::slice::from_ref(o), true).into_iter().next().unwrap_or_default();
                (out.h, out.value)
            }
            Net::Remote(n) => n.state(o),
        }
    }

    /// Every action's logit, and the value
    pub fn forward(&self, o: &Obs) -> Output {
        match self {
            Net::Mlp(n) => n.forward(o),
            Net::Tx(n) => n.forward(o),
            Net::PmWeb(n) => n.forward(o),
            Net::Custom(n) => n.forward_batch(std::slice::from_ref(o), true).into_iter().next().unwrap_or_default(),
            Net::Remote(n) => n.forward(o),
        }
    }

    /// Batched forward evaluation: coalesces an entire virtual-loss wave into one atomic GPU RPC on RemoteNet.
    pub fn forward_batch(&self, obs: &[Obs]) -> Vec<Output> {
        match self {
            Net::Remote(n) => n.forward_batch(obs),
            Net::Custom(n) => n.forward_batch(obs, false),
            Net::PmWeb(n) => obs.iter().map(|o| n.forward(o)).collect(),
            Net::Tx(n) => obs.iter().map(|o| n.forward(o)).collect(),
            Net::Mlp(n) => obs.iter().map(|o| n.forward(o)).collect(),
        }
    }

    pub fn has_belief(&self) -> bool {
        match self {
            Net::Mlp(n) => n.belief.is_some(),
            Net::Tx(_) => true,
            Net::PmWeb(n) => n.model.has_belief(),
            Net::Custom(n) => n.has_belief(),
            Net::Remote(n) => n.belief.is_some(),
        }
    }

    /// Each card's logit of being in the opponent's hand
    pub fn belief(&self, h: &[f32], cards: &[u32]) -> Vec<f32> {
        match self {
            Net::Mlp(n) => n.belief(h, cards),
            Net::Tx(n) => n.belief(h, cards),
            Net::PmWeb(n) => n.belief(h, cards),
            Net::Custom(n) => n.belief(h, cards),
            Net::Remote(n) => n.belief(h, cards),
        }
    }

    pub fn has_threat(&self) -> bool {
        match self {
            Net::Mlp(_) => false,
            Net::Tx(n) => n.threat.is_some(),
            Net::PmWeb(n) => n.model.has_threat(),
            Net::Custom(n) => n.has_threat(),
            Net::Remote(n) => n.threat.is_some(),
        }
    }

    pub fn threat(&self, h: &[f32]) -> [f32; BELIEF_META_F] {
        match self {
            Net::Mlp(_) => [f32::NAN; BELIEF_META_F],
            Net::Tx(n) => n.threat(h),
            Net::PmWeb(n) => n.threat(h),
            Net::Custom(n) => n.threat(h),
            Net::Remote(n) => n.threat(h),
        }
    }
}

/// Softmax of `logits / temp`
pub fn softmax(logits: &[f32], temp: f32) -> Vec<f32> {
    let t = temp.max(1e-3);
    let m = logits.iter().copied().fold(f32::MIN, f32::max);
    let e: Vec<f32> = logits.iter().map(|l| ((l - m) / t).sexp()).collect();
    let s: f32 = e.iter().sum();
    e.iter().map(|v| v / s).collect()
}

static CACHE: OnceLock<Mutex<HashMap<String, Arc<Net>>>> = OnceLock::new();

/// Registers raw `.pmnet` or `.pmweb` bytes in the process network cache under `key` (replaces any existing entry).
pub fn register_bytes(key: &str, bytes: &[u8]) -> Result<Arc<Net>, String> {
    let net = Arc::new(Net::parse(key, bytes)?);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    map.insert(key.to_string(), Arc::clone(&net));
    Ok(net)
}

/// Registers a custom neural evaluator under `key` (used by remote browser AI seats and async WebGPU batchers).
pub fn register_custom(key: &str, custom: Arc<dyn CustomNet>) -> Arc<Net> {
    let net = Arc::new(Net::Custom(custom));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    map.insert(key.to_string(), Arc::clone(&net));
    net
}

/// Removes a dynamic network entry from the process cache (call on game drop to prevent leaks).
pub fn unregister(key: &str) {
    if let Some(cache) = CACHE.get() {
        cache.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
    }
}

/// Looks up an already-registered network by key without hitting the filesystem.
pub fn get_cached(key: &str) -> Option<Arc<Net>> {
    CACHE.get().and_then(|c| c.lock().unwrap_or_else(|e| e.into_inner()).get(key).cloned())
}

/// Resolves the symbolic `"mythic"` network path in priority order:
/// 1) `PLAYMAT_AI_NET` env var
/// 2) `XMAGE_AI_NET_PATH` env var
/// 3) `/opt/xmage/models/mythic.pmnet` (or `.pmweb`)
/// 4) `./data/models/mythic.pmnet` (or `.pmweb`)
/// 5) `<repo>/data/models/mythic.pmnet` (or `.pmweb`)
pub fn resolve_mythic_path() -> Option<String> {
    let env_playmat = std::env::var("PLAYMAT_AI_NET").ok();
    let env_xmage = std::env::var("XMAGE_AI_NET_PATH").ok();
    let repo_pmnet = format!("{}/../../../data/models/mythic.pmnet", env!("CARGO_MANIFEST_DIR"));
    let repo_pmweb = format!("{}/../../../data/models/mythic.pmweb", env!("CARGO_MANIFEST_DIR"));
    resolve_mythic_with(
        env_playmat.as_deref(),
        env_xmage.as_deref(),
        &[
            "/opt/xmage/models/mythic.pmnet",
            "/opt/xmage/models/mythic.pmweb",
            "./data/models/mythic.pmnet",
            "./data/models/mythic.pmweb",
            &repo_pmnet,
            &repo_pmweb,
        ],
    )
}

fn resolve_mythic_with(env_playmat: Option<&str>, env_xmage: Option<&str>, fallbacks: &[&str]) -> Option<String> {
    for candidate in [env_playmat, env_xmage].into_iter().flatten() {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "builtin"
            || trimmed.starts_with("tcp://")
            || trimmed.starts_with("unix://")
            || trimmed.starts_with("unix:")
            || std::path::Path::new(trimmed).is_file()
        {
            return Some(trimmed.to_string());
        }
    }
    for &path in fallbacks {
        if std::path::Path::new(path).is_file() {
            return Some(path.to_string());
        }
    }
    None
}

/// The network at `path`, read once per process (`builtin`: shipped net; `mythic`: trained Mythic checkpoint;
/// `tcp://host:port`: GPU inference server)
pub fn load(path: &str) -> Result<Arc<Net>, String> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    // Hold the cache lock while loading/connecting so `--jobs 64` worker threads share ONE RemoteNet
    // TCP connection and coalesce into true B=32..64 GPU batches instead of opening 64 separate B=1 sockets!
    let mut map = cache.lock().unwrap();
    if let Some(n) = map.get(path) {
        let stale_remote = matches!(n.as_ref(), Net::Remote(r) if r.is_closed());
        if !stale_remote {
            return Ok(Arc::clone(n));
        }
        map.remove(path);
    }
    let resolved_owned;
    let effective = if path == "mythic" {
        resolved_owned = resolve_mythic_path().ok_or_else(|| {
            "mythic model not found (checked PLAYMAT_AI_NET, XMAGE_AI_NET_PATH, /opt/xmage/models/mythic.pmnet, data/models/mythic.pmnet)".to_string()
        })?;
        resolved_owned.as_str()
    } else {
        path
    };
    let net = if effective == "builtin" {
        Net::parse("builtin", BUILTIN)?
    } else if effective.starts_with("tcp://") || effective.starts_with("unix://") || effective.starts_with("unix:") {
        Net::Remote(Arc::new(RemoteNet::connect(effective)?))
    } else {
        let bytes = std::fs::read(effective).map_err(|e| format!("{effective}: {e}"))?;
        Net::parse(effective, &bytes)?
    };
    let net = Arc::new(net);
    map.insert(path.to_string(), Arc::clone(&net));
    Ok(net)
}

/// The network this build ships (`rust/rl` writes it): what `net=builtin` and an unset `Config::net` load
pub const BUILTIN: &[u8] = include_bytes!("net.pmnet");

/// The net a config names (`Config::net`, else the built-in one); falls back gracefully to the built-in
/// network if an optional external weight path is absent or unreadable.
pub fn of(net: &Option<String>) -> Arc<Net> {
    let path = net.as_deref().unwrap_or("builtin");
    match load(path) {
        Ok(n) => n,
        Err(e) if path != "builtin" => {
            static WARNED: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
            let mut warned = WARNED.get_or_init(|| Mutex::new(std::collections::HashSet::new())).lock().unwrap();
            if warned.insert(path.to_string()) {
                eprintln!("AI network {path:?} unavailable ({e}); falling back to builtin");
            }
            load("builtin").unwrap_or_else(|be| panic!("AI builtin network: {be}"))
        }
        Err(e) => panic!("AI network: {e}"),
    }
}

/// The value head as a score on the fitted score's scale (a logit times 1000), `WIN`/`LOSE` for a finished game
pub fn score(net: &Net, game: &playmat_engine::state::Game, seat: playmat_engine::state::Seat) -> i64 {
    let over = crate::eval::evaluate(game, seat);
    if over >= crate::eval::WIN || over <= crate::eval::LOSE {
        return over;
    }
    let q = playmat_engine::decide::Query::Priority { playable: Vec::new() };
    let o = obs::observe_for(game, seat, &q, &[], net.buckets());
    (net.state(&o).1 as f64 * 1000.0).clamp(-30_000.0, 30_000.0) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve_v2_once(mut stream: impl Read + Write + Send + 'static, local: Arc<Net>) {
        std::thread::spawn(move || {
            // Build protocol v2 handshake matching infer_server.py::pack_handshake
            let (dim, trunk, emb, bw, bb, tw_opt) = match &*local {
                Net::Tx(tx) => (
                    tx.dim as u32,
                    tx.trunk1.out as u32,
                    tx.emb.clone(),
                    tx.belief.w.clone(),
                    tx.belief.b.clone(),
                    tx.threat.as_ref().map(|th| (th.w.clone(), th.b.clone())),
                ),
                Net::Mlp(mlp) => {
                    let bl = mlp.belief.as_ref().unwrap();
                    (mlp.dim as u32, mlp.trunk2.out as u32, mlp.emb.clone(), bl.w.clone(), bl.b.clone(), None)
                }
                Net::PmWeb(_) | Net::Custom(_) | Net::Remote(_) => unreachable!(),
            };
            let flags: u8 = 1 | (if tw_opt.is_some() { 2 } else { 0 }) | 0x80;
            let mut hs = Vec::new();
            hs.extend_from_slice(&dim.to_le_bytes());
            hs.extend_from_slice(&obs::BUCKETS.to_le_bytes());
            hs.extend_from_slice(&trunk.to_le_bytes());
            hs.push(flags);
            for x in emb.iter().chain(&bw).chain(&bb) {
                hs.extend_from_slice(&x.to_le_bytes());
            }
            if let Some((tw, tb)) = tw_opt {
                for x in tw.iter().chain(&tb) {
                    hs.extend_from_slice(&x.to_le_bytes());
                }
            }
            if stream.write_all(&hs).is_err() {
                return;
            }
            loop {
                let mut hdr = [0u8; 16];
                if stream.read_exact(&mut hdr).is_err() {
                    break;
                }
                let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
                let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
                if b == 0 {
                    break;
                }
                let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
                let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
                let need_h = hdr[12] != 0;

                let glob_b = b * GLOB_F_V4 * 2;
                let eids_b = b * w_e * 2;
                let ents_b = b * w_e * ENT_F_V4 * 2;
                let em_b = b * w_e;
                let eridx_b = b * w_e;
                let ertyp_b = b * w_e;
                let aids_b = b * w_a * 2;
                let acts_b = b * w_a * ACT_F_V4 * 2;
                let am_b = b * w_a;
                let aent_b = b * w_a;
                let tot = glob_b + eids_b + ents_b + em_b + eridx_b + ertyp_b + aids_b + acts_b + am_b + aent_b;
                let mut raw = vec![0u8; tot];
                if stream.read_exact(&mut raw).is_err() {
                    break;
                }
                let o_glob = 0;
                let o_eids = o_glob + glob_b;
                let o_ents = o_eids + eids_b;
                let o_em = o_ents + ents_b;
                let o_eridx = o_em + em_b;
                let o_ertyp = o_eridx + eridx_b;
                let o_aids = o_ertyp + ertyp_b;
                let o_acts = o_aids + aids_b;
                let o_am = o_acts + acts_b;
                let o_aent = o_am + am_b;

                let mut vs = Vec::with_capacity(b);
                let mut ls = Vec::with_capacity(b * w_a);
                let mut hs_out = Vec::with_capacity(if need_h { b * trunk as usize } else { 0 });

                for i in 0..b {
                    let mut glob = Vec::with_capacity(GLOB_F_V4);
                    for c in raw[o_glob + i * GLOB_F_V4 * 2..o_glob + (i + 1) * GLOB_F_V4 * 2].as_chunks::<2>().0 {
                        glob.push(f16_to_f32(u16::from_le_bytes(*c)));
                    }
                    let em_row = &raw[o_em + i * w_e..o_em + (i + 1) * w_e];
                    let ne = em_row.iter().take_while(|&&m| m != 0).count();
                    let mut ent_ids = Vec::with_capacity(ne);
                    for c in raw[o_eids + i * w_e * 2..o_eids + i * w_e * 2 + ne * 2].as_chunks::<2>().0 {
                        ent_ids.push(u16::from_le_bytes(*c) as u32);
                    }
                    let mut ents = Vec::with_capacity(ne * ENT_F_V4);
                    for c in raw[o_ents + i * w_e * ENT_F_V4 * 2..o_ents + i * w_e * ENT_F_V4 * 2 + ne * ENT_F_V4 * 2]
                        .as_chunks::<2>()
                        .0
                    {
                        ents.push(f16_to_f32(u16::from_le_bytes(*c)));
                    }
                    let ent_rel_idx = raw[o_eridx + i * w_e..o_eridx + i * w_e + ne].to_vec();
                    let ent_rel_type = raw[o_ertyp + i * w_e..o_ertyp + i * w_e + ne].to_vec();

                    let am_row = &raw[o_am + i * w_a..o_am + (i + 1) * w_a];
                    let na = am_row.iter().take_while(|&&m| m != 0).count();
                    let mut act_ids = Vec::with_capacity(na);
                    for c in raw[o_aids + i * w_a * 2..o_aids + i * w_a * 2 + na * 2].as_chunks::<2>().0 {
                        act_ids.push(u16::from_le_bytes(*c) as u32);
                    }
                    let mut acts = Vec::with_capacity(na * ACT_F_V4);
                    for c in raw[o_acts + i * w_a * ACT_F_V4 * 2..o_acts + i * w_a * ACT_F_V4 * 2 + na * ACT_F_V4 * 2]
                        .as_chunks::<2>()
                        .0
                    {
                        acts.push(f16_to_f32(u16::from_le_bytes(*c)));
                    }
                    let act_ent_idx = raw[o_aent + i * w_a..o_aent + i * w_a + na].to_vec();

                    let decoded = Obs { glob, ents, ent_ids, ent_rel_idx, ent_rel_type, acts, act_ids, act_ent_idx };
                    let out = local.forward(&decoded);
                    vs.push(out.value);
                    for a_k in 0..w_a {
                        ls.push(out.logits.get(a_k).copied().unwrap_or(0.0));
                    }
                    if need_h {
                        hs_out.extend_from_slice(&out.h);
                    }
                }
                let rtrunk: u32 = if need_h { trunk } else { 0 };
                let mut resp = Vec::with_capacity(12 + (vs.len() + ls.len() + hs_out.len()) * 4);
                resp.extend_from_slice(&req_id.to_le_bytes());
                resp.extend_from_slice(&(b as u32).to_le_bytes());
                resp.extend_from_slice(&rtrunk.to_le_bytes());
                for x in vs.iter().chain(&ls).chain(&hs_out) {
                    resp.extend_from_slice(&x.to_le_bytes());
                }
                if stream.write_all(&resp).is_err() {
                    break;
                }
            }
        });
    }

    #[test]
    fn remote_net_v2_round_trips_need_h_0_and_1_over_tcp_and_unix() {
        let tx_bytes = include_bytes!("../tests/tx_rel_small.pmnet");
        let local = Arc::new(Net::parse("tx_rel_small", tx_bytes).expect("parse tx_rel_small"));
        let obs1 = Obs {
            glob: (0..GLOB_F).map(|i| (i as f32) * 0.03 - 1.0).collect(),
            ents: (0..ENT_F * 3).map(|i| ((i % 7) as f32) * 0.2).collect(),
            ent_ids: vec![10, 250, 1024],
            ent_rel_idx: vec![1, NO_ENT, 0],
            ent_rel_type: vec![2, 0, 1],
            acts: (0..ACT_F * 3).map(|i| ((i % 5) as f32) * 0.25).collect(),
            act_ids: vec![0, 10, 250],
            act_ent_idx: vec![NO_ENT, 0, 1],
        };
        let mut obs2 = obs1.clone();
        obs2.glob[0] = 0.75;
        obs2.acts.truncate(ACT_F * 2);
        obs2.act_ids.truncate(2);
        obs2.act_ent_idx.truncate(2);

        let expected1 = local.forward(&obs1);
        let expected2 = local.forward(&obs2);

        // 1. Test over TCP loopback
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind tcp");
        let addr = listener.local_addr().unwrap();
        let local_tcp = Arc::clone(&local);
        std::thread::spawn(move || {
            if let Ok((s, _)) = listener.accept() {
                serve_v2_once(s, local_tcp);
            }
        });
        let remote_tcp = RemoteNet::connect(&format!("tcp://{addr}")).expect("connect tcp");

        // need_h = 1 (root forward)
        let r1_with_h = remote_tcp.forward(&obs1);
        assert_eq!(r1_with_h.h.len(), expected1.h.len());
        assert!(!r1_with_h.h.is_empty());
        assert!((r1_with_h.value - expected1.value).abs() < 5e-3, "{} vs {}", r1_with_h.value, expected1.value);
        for (a, b) in r1_with_h.logits.iter().zip(&expected1.logits) {
            assert!((a - b).abs() < 5e-3, "logit {a} vs {b}");
        }

        // need_h = 0 (leaf forward_batch & forward_no_h)
        let r_batch = remote_tcp.forward_batch(&[obs1.clone(), obs2.clone()]);
        assert_eq!(r_batch.len(), 2);
        assert!(r_batch[0].h.is_empty(), "forward_batch (need_h=0) must omit h vector");
        assert!(r_batch[1].h.is_empty(), "forward_batch (need_h=0) must omit h vector");
        assert!((r_batch[0].value - r1_with_h.value).abs() < 1e-5);
        assert!((r_batch[1].value - expected2.value).abs() < 5e-3);
        assert_eq!(r_batch[1].logits.len(), 2);

        let r_single_no_h = remote_tcp.forward_no_h(&obs2);
        assert!(r_single_no_h.h.is_empty(), "forward_no_h must omit h vector");
        assert!((r_single_no_h.value - r_batch[1].value).abs() < 1e-5);

        // 2. Test over Unix domain socket + concurrent pipelined callers
        #[cfg(unix)]
        {
            let sock_path = std::env::temp_dir().join(format!("playmat_v2_test_{}.sock", std::process::id()));
            let _ = std::fs::remove_file(&sock_path);
            let ulistener = std::os::unix::net::UnixListener::bind(&sock_path).expect("bind unix");
            let local_unix = Arc::clone(&local);
            std::thread::spawn(move || {
                if let Ok((s, _)) = ulistener.accept() {
                    serve_v2_once(s, local_unix);
                }
            });
            let remote_unix =
                Arc::new(RemoteNet::connect(&format!("unix://{}", sock_path.display())).expect("connect unix"));
            std::thread::scope(|s| {
                for t in 0..4 {
                    let ru = Arc::clone(&remote_unix);
                    let o1 = obs1.clone();
                    let o2 = obs2.clone();
                    let exp_h_len = expected1.h.len();
                    s.spawn(move || {
                        for iter in 0..4 {
                            if (t + iter) % 2 == 0 {
                                let out = ru.forward(&o1);
                                assert_eq!(out.h.len(), exp_h_len);
                            } else {
                                let outs = ru.forward_batch(&[o1.clone(), o2.clone()]);
                                assert!(outs[0].h.is_empty() && outs[1].h.is_empty());
                            }
                        }
                    });
                }
            });
            drop(remote_unix);
            let _ = std::fs::remove_file(&sock_path);
        }
    }

    #[test]
    fn remote_net_v2_supports_32k_buckets_u16_ids_and_act_q() {
        let buckets: u32 = crate::obs::BUCKETS_32K as u32;
        let dim: u32 = 256;
        let trunk: u32 = 64;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind tcp 32k");
        let addr = listener.local_addr().unwrap();

        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            // Handshake flags: 0x01 (belief) | 0x02 (threat) | 0x04 (act_q) | 0x80 (proto v2)
            let flags: u8 = 0x87;
            let mut hs = Vec::with_capacity(13 + ((buckets * dim + dim * trunk + dim + 8 * trunk + 8) as usize) * 4);
            hs.extend_from_slice(&dim.to_le_bytes());
            hs.extend_from_slice(&buckets.to_le_bytes());
            hs.extend_from_slice(&trunk.to_le_bytes());
            hs.push(flags);
            // Distinct embedding for bucket 31_000 and 32_767 to verify large 33.5 MB table + belief dot product
            let mut emb = vec![0.0f32; (buckets * dim) as usize];
            emb[31_000 * dim as usize] = 2.5;
            emb[32_767 * dim as usize + 1] = -1.5;
            let mut bw = vec![0.0f32; (dim * trunk) as usize];
            bw[0] = 1.0; // dim 0 reads h[0]
            bw[trunk as usize + 1] = 1.0; // dim 1 reads h[1]
            let bb = vec![0.25f32; dim as usize];
            let tw = vec![0.0f32; (8 * trunk) as usize];
            let tb = vec![0.5f32; 8];
            for v in emb.iter().chain(&bw).chain(&bb).chain(&tw).chain(&tb) {
                hs.extend_from_slice(&v.to_le_bytes());
            }
            if stream.write_all(&hs).is_err() {
                return;
            }

            let mut hdr = [0u8; 16];
            while stream.read_exact(&mut hdr).is_ok() {
                let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
                let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
                let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
                let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
                let need_h = hdr[12] != 0;
                if b == 0 {
                    break;
                }
                let payload_len = b * GLOB_F_V4 * 2
                    + b * w_e * 2
                    + b * w_e * ENT_F_V4 * 2
                    + b * w_e * 3
                    + b * w_a * 2
                    + b * w_a * ACT_F_V4 * 2
                    + b * w_a * 2;
                let mut buf = vec![0u8; payload_len];
                if stream.read_exact(&mut buf).is_err() {
                    break;
                }
                let eids_off = b * GLOB_F_V4 * 2;
                let aids_off = eids_off + b * w_e * 2 + b * w_e * ENT_F_V4 * 2 + b * w_e * 3;
                // Verify unsigned u16 IDs >= 32768 arrive intact without signed i16 wrap
                let e0 = u16::from_le_bytes(buf[eids_off..eids_off + 2].try_into().unwrap());
                let e1 = u16::from_le_bytes(buf[eids_off + 2..eids_off + 4].try_into().unwrap());
                let a1 = u16::from_le_bytes(buf[aids_off + 2..aids_off + 4].try_into().unwrap());
                assert_eq!(e0, 32_767);
                assert_eq!(e1, 45_000);
                assert_eq!(a1, 32_768);

                let rtrunk: u32 = if need_h { trunk } else { 0 };
                let mut resp = Vec::new();
                resp.extend_from_slice(&req_id.to_le_bytes());
                resp.extend_from_slice(&(b as u32).to_le_bytes());
                resp.extend_from_slice(&rtrunk.to_le_bytes());
                for bi in 0..b {
                    let val = 0.5f32 + bi as f32 * 0.25;
                    resp.extend_from_slice(&val.to_le_bytes());
                }
                for bi in 0..b {
                    for ak in 0..w_a {
                        let lg = (bi as f32) - (ak as f32) * 0.5;
                        resp.extend_from_slice(&lg.to_le_bytes());
                    }
                }
                for bi in 0..b {
                    for ak in 0..w_a {
                        let q = (0.15f32 + 0.35f32 * ak as f32 + 0.05f32 * bi as f32).clamp(0.01, 0.99);
                        resp.extend_from_slice(&crate::selfplay::f16(q).to_le_bytes());
                    }
                }
                if need_h {
                    for _ in 0..b {
                        let mut h = vec![0.0f32; trunk as usize];
                        h[0] = 2.0;
                        h[1] = 3.0;
                        for x in h {
                            resp.extend_from_slice(&x.to_le_bytes());
                        }
                    }
                }
                if stream.write_all(&resp).is_err() {
                    break;
                }
            }
        });

        let net = Net::Remote(Arc::new(RemoteNet::connect(&format!("tcp://{addr}")).expect("connect 32k")));
        assert_eq!(net.buckets(), crate::obs::BUCKETS_32K);

        let obs = Obs {
            glob: vec![0.25; GLOB_F],
            ents: vec![0.1; ENT_F * 2],
            ent_ids: vec![32_767, 45_000],
            ent_rel_idx: vec![NO_ENT, 0],
            ent_rel_type: vec![0, 1],
            acts: vec![0.2; ACT_F * 3],
            act_ids: vec![0, 32_768, 31_000],
            act_ent_idx: vec![NO_ENT, 0, 1],
        };

        // 1. Root forward (`need_h = 1`) + 32k belief check
        let out_h = net.forward(&obs);
        assert_eq!(out_h.h.len(), trunk as usize);
        assert_eq!(out_h.act_q.len(), 3);
        assert!((out_h.act_q[0] - 0.15).abs() < 2e-3);
        assert!((out_h.act_q[1] - 0.50).abs() < 2e-3);
        assert!((out_h.act_q[2] - 0.85).abs() < 2e-3);
        let bl = net.belief(&out_h.h, &[31_000, 32_767]);
        // q[0] = 1*2.0 + 0.25 = 2.25 => emb[31_000, 0] * q[0] = 2.5 * 2.25 = 5.625
        // q[1] = 1*3.0 + 0.25 = 3.25 => emb[32_767, 1] * q[1] = -1.5 * 3.25 = -4.875
        assert!((bl[0] - 5.625).abs() < 1e-4, "got {}", bl[0]);
        assert!((bl[1] - (-4.875)).abs() < 1e-4, "got {}", bl[1]);

        // 2. Leaf batch forward (`need_h = 0`)
        let outs_no_h = net.forward_batch(&[obs.clone(), obs]);
        assert_eq!(outs_no_h.len(), 2);
        assert!(outs_no_h[0].h.is_empty() && outs_no_h[1].h.is_empty());
        assert_eq!(outs_no_h[0].act_q.len(), 3);
        assert_eq!(outs_no_h[1].act_q.len(), 3);
        assert!((outs_no_h[1].act_q[2] - 0.90).abs() < 2e-3);
    }

    #[test]
    fn remote_net_v2_obsv5_flag_0x08_and_legacy_v4_wire_projection() {
        // Construct a 90-entity (> MAX_ENT_V4=80) Obs-v6 observation with K=3 relational edges and v5+v6 tail features
        let n_ents = 90usize;
        let n_acts = 3usize;
        let mut glob = vec![0.0f32; GLOB_F];
        glob[0] = 0.5;
        glob[100] = 0.75; // Obs-v5 tail [97..113]
        glob[112] = 0.5;
        glob[120] = 1.25; // Obs-v6 tail [113..129]
        let mut ents = vec![0.0f32; n_ents * ENT_F];
        for e in 0..n_ents {
            ents[e * ENT_F + 2] = 1.0;
            ents[e * ENT_F + 61] = 0.25 + (e as f32) * 0.01; // Obs-v5 tail [49..65]
            ents[e * ENT_F + 72] = 0.5; // Obs-v6 tail [65..81]
        }
        let ent_ids: Vec<u32> = (0..n_ents).map(|e| 100 + e as u32).collect();
        let mut ent_rel_idx = vec![NO_ENT; n_ents * REL_K];
        let mut ent_rel_type = vec![0u8; n_ents * REL_K];
        // Entity 0 targets entities (1, 2, 85) across K=3 slots
        ent_rel_idx[0] = 1;
        ent_rel_type[0] = 1;
        ent_rel_idx[1] = 2;
        ent_rel_type[1] = 1;
        ent_rel_idx[2] = 85;
        ent_rel_type[2] = 2;
        // Entity 5 points to entity 88 in primary slot 0 (out of bounds for legacy w_e=80, valid for v5/v6 w_e=95)
        ent_rel_idx[5 * REL_K] = 88;
        ent_rel_type[5 * REL_K] = 3;

        let mut acts = vec![0.0f32; n_acts * ACT_F];
        acts[68] = 1.0; // WUBRGC red one-hot in Obs-v5 tail [65..77]
        acts[ACT_F + 75] = -1.0; // yes_no_sign in Obs-v5 tail
        acts[2 * ACT_F + 76] = 0.5;
        acts[2 * ACT_F + 85] = -1.0; // Omen face sign in Obs-v6 tail [77..93]
        let act_ids = vec![0, 500, 1200];
        let act_ent_idx = vec![NO_ENT, 2, 85]; // action 2 binds to entity 85 (>= 80)

        let obs_v6 = Obs { glob, ents, ent_ids, ent_rel_idx, ent_rel_type, acts, act_ids, act_ent_idx };

        // 0. Server advertising `flags = 0x80 | 0x10` (`has_obsv6 = true`): receives full 129 / 81 / 93 / w_e=95 / w_a=8 + w_a=0 state-only
        let l_v6 = TcpListener::bind("127.0.0.1:0").expect("bind v6");
        let addr_v6 = l_v6.local_addr().unwrap();
        let j_v6 = std::thread::spawn(move || {
            let (mut s, _) = l_v6.accept().expect("accept v6");
            let mut hs = Vec::new();
            hs.extend_from_slice(&16u32.to_le_bytes());
            hs.extend_from_slice(&(crate::obs::BUCKETS_32K as u32).to_le_bytes());
            hs.extend_from_slice(&4u32.to_le_bytes());
            hs.push(0x92u8); // proto_v2 (0x80) | has_obsv6 (0x10) | has_threat (0x02) -> 12-row threat head
            let tw = [0.0f32; 12 * 4];
            let mut tb = [0.25f32; 12];
            tb[11] = 1.5;
            for v in tw.iter().chain(&tb) {
                hs.extend_from_slice(&v.to_le_bytes());
            }
            s.write_all(&hs).unwrap();

            // Request 1: 90 entities -> w_e = 95 (`1 + 95 = 96` 16-aligned!), 3 actions -> w_a = 8
            let mut hdr = [0u8; 16];
            s.read_exact(&mut hdr).unwrap();
            let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
            let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
            let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
            let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
            assert_eq!(b, 1);
            assert_eq!(w_e, 95, "90 entities must align to w_e=95 so T=1+w_e=96 is 16-aligned");
            assert_eq!(w_a, 8, "3 actions must align to w_a=8");
            let glob_b = b * GLOB_F * 2;
            let eids_b = b * w_e * 2;
            let ents_b = b * w_e * ENT_F * 2;
            let em_b = b * w_e;
            let eridx_b = b * w_e * REL_K;
            let ertyp_b = b * w_e * REL_K;
            let aids_b = b * w_a * 2;
            let acts_b = b * w_a * ACT_F * 2;
            let am_b = b * w_a;
            let aent_b = b * w_a;
            let mut raw =
                vec![0u8; glob_b + eids_b + ents_b + em_b + eridx_b + ertyp_b + aids_b + acts_b + am_b + aent_b];
            s.read_exact(&mut raw).unwrap();
            let g120 = f16_to_f32(u16::from_le_bytes(raw[120 * 2..120 * 2 + 2].try_into().unwrap()));
            assert!((g120 - 1.25).abs() < 1e-3);
            let o_ents = glob_b + eids_b;
            let e10_c72_off = o_ents + (10 * ENT_F + 72) * 2;
            let e10_c72 = f16_to_f32(u16::from_le_bytes(raw[e10_c72_off..e10_c72_off + 2].try_into().unwrap()));
            assert!((e10_c72 - 0.5).abs() < 1e-3);
            let o_acts = o_ents + ents_b + em_b + eridx_b + ertyp_b + aids_b;
            let a2_c85_off = o_acts + (2 * ACT_F + 85) * 2;
            let a2_c85 = f16_to_f32(u16::from_le_bytes(raw[a2_c85_off..a2_c85_off + 2].try_into().unwrap()));
            assert!((a2_c85 - (-1.0)).abs() < 1e-3);

            let mut resp = Vec::new();
            resp.extend_from_slice(&req_id.to_le_bytes());
            resp.extend_from_slice(&1u32.to_le_bytes());
            resp.extend_from_slice(&0u32.to_le_bytes());
            resp.extend_from_slice(&2.0f32.to_le_bytes());
            for ak in 0..w_a {
                resp.extend_from_slice(&(ak as f32).to_le_bytes());
            }
            s.write_all(&resp).unwrap();

            // Request 2: state-only observation (`n_acts == 0`) must send `w_a == 0` so server skips `_decode_actions`!
            s.read_exact(&mut hdr).unwrap();
            let req_id2 = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
            let w_e2 = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
            let w_a2 = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
            assert_eq!(w_a2, 0, "0-action leaf/mulligan query must send w_a=0 on wire");
            let len2 = GLOB_F * 2 + w_e2 * 2 + w_e2 * ENT_F * 2 + w_e2 + w_e2 * REL_K * 2;
            let mut raw2 = vec![0u8; len2];
            s.read_exact(&mut raw2).unwrap();
            let mut resp2 = Vec::new();
            resp2.extend_from_slice(&req_id2.to_le_bytes());
            resp2.extend_from_slice(&1u32.to_le_bytes());
            resp2.extend_from_slice(&0u32.to_le_bytes());
            resp2.extend_from_slice(&0.75f32.to_le_bytes());
            s.write_all(&resp2).unwrap();
        });

        let r_v6 = RemoteNet::connect(&format!("tcp://{addr_v6}")).expect("connect v6");
        assert!(r_v6.is_obsv6() && r_v6.is_obsv5());
        let th_v6 = r_v6.threat(&[0.0; 4]);
        assert!((th_v6[11] - 1.5).abs() < 1e-5);
        let out_v6 = r_v6.forward_no_h(&obs_v6);
        assert!((out_v6.value - 2.0).abs() < 1e-5);
        assert_eq!(out_v6.logits, vec![0.0, 1.0, 2.0]);
        let mut obs_no_act = obs_v6.clone();
        obs_no_act.acts.clear();
        obs_no_act.act_ids.clear();
        obs_no_act.act_ent_idx.clear();
        let out_leaf = r_v6.forward_no_h(&obs_no_act);
        assert!((out_leaf.value - 0.75).abs() < 1e-5);
        assert!(out_leaf.logits.is_empty());
        drop(r_v6);
        j_v6.join().unwrap();

        // 1. Server advertising `flags = 0x80 | 0x08` (`has_obsv5 = true, has_obsv6 = false`): projects Obs-v6 onto 113 / 65 / 77 / w_e=95 / K=3
        let l_v5 = TcpListener::bind("127.0.0.1:0").expect("bind v5");
        let addr_v5 = l_v5.local_addr().unwrap();
        let j_v5 = std::thread::spawn(move || {
            let (mut s, _) = l_v5.accept().expect("accept v5");
            let mut hs = Vec::new();
            hs.extend_from_slice(&16u32.to_le_bytes());
            hs.extend_from_slice(&(crate::obs::BUCKETS_32K as u32).to_le_bytes());
            hs.extend_from_slice(&32u32.to_le_bytes());
            hs.push(0x88u8); // proto_v2 (0x80) | has_obsv5 (0x08)
            s.write_all(&hs).unwrap();

            let mut hdr = [0u8; 16];
            s.read_exact(&mut hdr).unwrap();
            let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
            let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
            let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
            let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
            assert_eq!(b, 1);
            assert_eq!(w_e, 95, "90 entities must pad to w_e=95 on Obs-v5 server");
            assert_eq!(w_a, 8);

            let glob_b = b * GLOB_F_V5 * 2;
            let eids_b = b * w_e * 2;
            let ents_b = b * w_e * ENT_F_V5 * 2;
            let em_b = b * w_e;
            let eridx_b = b * w_e * REL_K;
            let ertyp_b = b * w_e * REL_K;
            let aids_b = b * w_a * 2;
            let acts_b = b * w_a * ACT_F_V5 * 2;
            let am_b = b * w_a;
            let aent_b = b * w_a;
            let mut raw =
                vec![0u8; glob_b + eids_b + ents_b + em_b + eridx_b + ertyp_b + aids_b + acts_b + am_b + aent_b];
            s.read_exact(&mut raw).unwrap();

            // Check glob[100] = 0.75
            let g100 = f16_to_f32(u16::from_le_bytes(raw[100 * 2..100 * 2 + 2].try_into().unwrap()));
            assert!((g100 - 0.75).abs() < 1e-3);
            // Check entity 85 feature [61] arrived intact
            let o_ents = glob_b + eids_b;
            let e85_c61_off = o_ents + (85 * ENT_F_V5 + 61) * 2;
            let e85_c61 = f16_to_f32(u16::from_le_bytes(raw[e85_c61_off..e85_c61_off + 2].try_into().unwrap()));
            assert!((e85_c61 - 1.10).abs() < 2e-3, "got {e85_c61}");
            // Check K=3 relational edges for entity 0: (1, 1), (2, 1), (85, 2), and entity 5 slot 0: (88, 3)
            let o_eridx = o_ents + ents_b + em_b;
            let o_ertyp = o_eridx + eridx_b;
            assert_eq!(&raw[o_eridx..o_eridx + 3], &[1, 2, 85]);
            assert_eq!(&raw[o_ertyp..o_ertyp + 3], &[1, 1, 2]);
            assert_eq!(raw[o_eridx + 5 * REL_K], 88);
            assert_eq!(raw[o_ertyp + 5 * REL_K], 3);
            assert_eq!(raw[o_eridx + 5 * REL_K + 1], NO_ENT);
            // Check action[0][68] == 1.0 and action[2] act_ent_idx == 85
            let o_acts = o_ertyp + ertyp_b + aids_b;
            let a0_c68 = f16_to_f32(u16::from_le_bytes(raw[o_acts + 68 * 2..o_acts + 68 * 2 + 2].try_into().unwrap()));
            assert!((a0_c68 - 1.0).abs() < 1e-3);
            let o_aent = o_acts + acts_b + am_b;
            assert_eq!(&raw[o_aent..o_aent + 3], &[NO_ENT, 2, 85]);

            let mut resp = Vec::new();
            resp.extend_from_slice(&req_id.to_le_bytes());
            resp.extend_from_slice(&1u32.to_le_bytes());
            resp.extend_from_slice(&0u32.to_le_bytes());
            resp.extend_from_slice(&1.25f32.to_le_bytes());
            for ak in 0..w_a {
                resp.extend_from_slice(&(ak as f32).to_le_bytes());
            }
            s.write_all(&resp).unwrap();
        });

        let r_v5 = RemoteNet::connect(&format!("tcp://{addr_v5}")).expect("connect v5");
        assert!(r_v5.is_obsv5() && !r_v5.is_obsv6());
        let out_v5 = r_v5.forward_no_h(&obs_v6);
        assert!((out_v5.value - 1.25).abs() < 1e-5);
        assert_eq!(out_v5.logits, vec![0.0, 1.0, 2.0]);
        drop(r_v5);
        j_v5.join().unwrap();

        // 2. Legacy server advertising `flags = 0x80` (`has_obsv5 = false`): projects same Obs-v6 onto 97/49/65/w_e=80/K=1
        let l_v4 = TcpListener::bind("127.0.0.1:0").expect("bind v4");
        let addr_v4 = l_v4.local_addr().unwrap();
        let j_v4 = std::thread::spawn(move || {
            let (mut s, _) = l_v4.accept().expect("accept v4");
            let mut hs = Vec::new();
            hs.extend_from_slice(&16u32.to_le_bytes());
            hs.extend_from_slice(&crate::obs::BUCKETS.to_le_bytes());
            hs.extend_from_slice(&32u32.to_le_bytes());
            hs.push(0x80u8); // proto_v2 without 0x08
            s.write_all(&hs).unwrap();

            let mut hdr = [0u8; 16];
            s.read_exact(&mut hdr).unwrap();
            let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
            let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
            let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
            let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
            assert_eq!(b, 1);
            assert_eq!(w_e, 80, "legacy Obs-v4 server must cap w_e at MAX_ENT_V4=80");
            assert_eq!(w_a, 4);

            let glob_b = b * GLOB_F_V4 * 2;
            let eids_b = b * w_e * 2;
            let ents_b = b * w_e * ENT_F_V4 * 2;
            let em_b = b * w_e;
            let eridx_b = b * w_e;
            let ertyp_b = b * w_e;
            let aids_b = b * w_a * 2;
            let acts_b = b * w_a * ACT_F_V4 * 2;
            let am_b = b * w_a;
            let aent_b = b * w_a;
            let mut raw =
                vec![0u8; glob_b + eids_b + ents_b + em_b + eridx_b + ertyp_b + aids_b + acts_b + am_b + aent_b];
            s.read_exact(&mut raw).unwrap();

            let o_eridx = glob_b + eids_b + ents_b + em_b;
            let o_ertyp = o_eridx + eridx_b;
            // Entity 0 primary slot 0 -> (1, 1); entity 5 primary slot 0 pointed to 88 >= 80 -> sanitized to (NO_ENT, 0)
            assert_eq!(raw[o_eridx], 1);
            assert_eq!(raw[o_ertyp], 1);
            assert_eq!(raw[o_eridx + 5], NO_ENT);
            assert_eq!(raw[o_ertyp + 5], 0);
            // Action 2 pointed to entity 85 >= 80 -> sanitized to NO_ENT
            let o_aent = o_ertyp + ertyp_b + aids_b + acts_b + am_b;
            assert_eq!(&raw[o_aent..o_aent + 3], &[NO_ENT, 2, NO_ENT]);

            let mut resp = Vec::new();
            resp.extend_from_slice(&req_id.to_le_bytes());
            resp.extend_from_slice(&1u32.to_le_bytes());
            resp.extend_from_slice(&0u32.to_le_bytes());
            resp.extend_from_slice(&(-0.5f32).to_le_bytes());
            for ak in 0..w_a {
                resp.extend_from_slice(&(ak as f32 * 0.5).to_le_bytes());
            }
            s.write_all(&resp).unwrap();
        });

        let r_v4 = RemoteNet::connect(&format!("tcp://{addr_v4}")).expect("connect v4");
        assert!(!r_v4.is_obsv5() && !r_v4.is_obsv6());
        let out_v4 = r_v4.forward_no_h(&obs_v6);
        assert!((out_v4.value - (-0.5)).abs() < 1e-5);
        assert_eq!(out_v4.logits, vec![0.0, 0.5, 1.0]);
        drop(r_v4);
        j_v4.join().unwrap();
    }

    #[test]
    fn remote_net_evicts_closed_cache_entry_and_panics_on_midflight_drop() {
        use std::net::TcpListener;

        let mut obs = Obs {
            glob: vec![0.0; GLOB_F],
            ents: Vec::new(),
            ent_ids: Vec::new(),
            ent_rel_idx: Vec::new(),
            ent_rel_type: Vec::new(),
            acts: vec![0.0; 2 * ACT_F],
            act_ids: vec![1, 2],
            act_ent_idx: vec![NO_ENT, NO_ENT],
        };
        obs.glob[0] = 1.0;

        // 1. Server closes mid-request without replying -> forward_batch must panic (never return uniform 0.0)
        let l1 = TcpListener::bind("127.0.0.1:0").expect("bind 1");
        let addr1 = l1.local_addr().unwrap();
        let url1 = format!("tcp://{addr1}");
        let j1 = std::thread::spawn(move || {
            let (mut s, _) = l1.accept().expect("accept 1");
            let mut hs = Vec::new();
            hs.extend_from_slice(&16u32.to_le_bytes());
            hs.extend_from_slice(&crate::obs::BUCKETS.to_le_bytes());
            hs.extend_from_slice(&32u32.to_le_bytes());
            hs.push(0x90u8); // proto_v2 + Obs-v6
            s.write_all(&hs).unwrap();
            let mut hdr = [0u8; 16];
            let _ = s.read_exact(&mut hdr);
            // Drop socket abruptly without sending reply!
        });
        let cached1 = load(&url1).expect("load url1");
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = cached1.forward_batch(std::slice::from_ref(&obs));
        }));
        assert!(panicked.is_err(), "RemoteNet must panic on dropped inference socket instead of returning 0.0 logits");
        if let Net::Remote(r) = cached1.as_ref() {
            assert!(r.is_closed() && r.is_poisoned());
        } else {
            panic!("expected Net::Remote");
        }
        j1.join().unwrap();

        // 2. If the OS reuses the exact same port for a new server, `load(&url1)` must evict the closed entry and reconnect
        if let Ok(l2) = TcpListener::bind(addr1) {
            let j2 = std::thread::spawn(move || {
                let (mut s, _) = l2.accept().expect("accept 2");
                let mut hs = Vec::new();
                hs.extend_from_slice(&16u32.to_le_bytes());
                hs.extend_from_slice(&crate::obs::BUCKETS.to_le_bytes());
                hs.extend_from_slice(&32u32.to_le_bytes());
                hs.push(0x90u8);
                s.write_all(&hs).unwrap();
                let mut hdr = [0u8; 16];
                s.read_exact(&mut hdr).unwrap();
                let req_id = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
                let b = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
                let w_e = u16::from_le_bytes(hdr[8..10].try_into().unwrap()) as usize;
                let w_a = u16::from_le_bytes(hdr[10..12].try_into().unwrap()) as usize;
                let need = b * GLOB_F * 2 + b * w_e * (2 + ENT_F * 2 + 1 + 2 * REL_K) + b * w_a * (2 + ACT_F * 2 + 2);
                let mut raw = vec![0u8; need];
                s.read_exact(&mut raw).unwrap();
                let mut resp = Vec::new();
                resp.extend_from_slice(&req_id.to_le_bytes());
                resp.extend_from_slice(&1u32.to_le_bytes());
                resp.extend_from_slice(&0u32.to_le_bytes());
                resp.extend_from_slice(&2.5f32.to_le_bytes());
                for ak in 0..w_a {
                    resp.extend_from_slice(&(3.0f32 + ak as f32).to_le_bytes());
                }
                s.write_all(&resp).unwrap();
            });
            let cached2 = load(&url1).expect("reload reused url1");
            assert!(!Arc::ptr_eq(&cached1, &cached2), "load() must evict closed RemoteNet on port reuse");
            let outs = cached2.forward_batch(std::slice::from_ref(&obs));
            assert_eq!(outs[0].logits, vec![3.0, 4.0]);
            assert!((outs[0].value - 2.5).abs() < 1e-5);
            unregister(&url1);
            drop(cached2);
            j2.join().unwrap();
        } else {
            unregister(&url1);
        }
    }

    #[test]
    fn mythic_path_resolution_precedence_and_fallback() {
        let dir = std::env::temp_dir().join(format!("playmat-mythic-res-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p_env1 = dir.join("env1.pmnet");
        let p_env2 = dir.join("env2.pmnet");
        let p_opt = dir.join("opt.pmnet");
        let p_repo = dir.join("repo.pmnet");
        for p in [&p_env1, &p_env2, &p_opt, &p_repo] {
            std::fs::write(p, b"placeholder").unwrap();
        }
        let s1 = p_env1.to_str().unwrap();
        let s2 = p_env2.to_str().unwrap();
        let so = p_opt.to_str().unwrap();
        let sr = p_repo.to_str().unwrap();

        // 1. PLAYMAT_AI_NET wins over XMAGE_AI_NET_PATH and filesystem fallbacks
        assert_eq!(resolve_mythic_with(Some(s1), Some(s2), &[so, sr]).as_deref(), Some(s1));
        // 2. XMAGE_AI_NET_PATH wins when PLAYMAT_AI_NET is unset or missing on disk
        assert_eq!(resolve_mythic_with(Some("/nonexistent/a.pmnet"), Some(s2), &[so, sr]).as_deref(), Some(s2));
        // 3. First readable fallback wins when env vars are unset
        assert_eq!(resolve_mythic_with(None, None, &["/nonexistent/opt.pmnet", so, sr]).as_deref(), Some(so));
        // 4. Returns None when nothing exists (caller net::of falls back to builtin)
        assert_eq!(resolve_mythic_with(None, None, &["/nonexistent/a.pmnet", "/nonexistent/b.pmnet"]), None);
        // 5. net::of gracefully falls back to builtin when an optional path is absent
        let fallback = of(&Some("/nonexistent/mythic-absent.pmnet".to_string()));
        assert!(fallback.buckets() >= 4096);
        let _ = std::fs::remove_dir_all(&dir);

        // 6. If a local mythic model is installed, net::load("mythic") parses it cleanly and produces finite outputs
        if resolve_mythic_path().is_some() {
            let m = load("mythic").expect("load installed mythic model");
            assert!(m.buckets() >= 4096);
            let obs = Obs {
                glob: vec![0.0; GLOB_F],
                ents: Vec::new(),
                ent_ids: Vec::new(),
                ent_rel_idx: Vec::new(),
                ent_rel_type: Vec::new(),
                acts: vec![0.0; 2 * ACT_F],
                act_ids: vec![1, 2],
                act_ent_idx: vec![NO_ENT, NO_ENT],
            };
            let out = m.forward(&obs);
            assert!(out.value.is_finite(), "mythic value must be finite");
            assert_eq!(out.logits.len(), 2);
            assert!(out.logits.iter().all(|v| v.is_finite()), "mythic logits must be finite");
        }
    }
}
