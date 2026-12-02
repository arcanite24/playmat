//! High-performance CPU inference kernels for `Q8_0`, `Q4_0`, and `F32` tensors.
//!
//! - On `wasm32` with `+simd128`, `dot_q8_block32` uses explicit `i32x4_dot_i16x8` (`pmaddwd` on x86_64,
//!   `smlal` on ARM64) over dynamically int8-quantized input rows (3-4x faster than scalar FP32 WASM).
//! - On native x86_64 / aarch64, inner loops are 32-wide fixed-length slices that LLVM auto-vectorizes cleanly
//!   to AVX2 / NEON dot products.

use crate::format::{Tensor, TensorData, BLOCK_SIZE};

/// Linear layer backed by a `Q8_0`, `Q4_0`, or `F32` weight matrix `[out, inp]` and optional `f32` bias `[out]`.
#[derive(Clone, Debug)]
pub struct QLinear {
    pub weight: Tensor,
    pub bias: Option<Vec<f32>>,
    pub out_dim: usize,
    pub in_dim: usize,
}

impl QLinear {
    pub fn new(weight: Tensor, bias: Option<Vec<f32>>) -> Result<Self, String> {
        if weight.shape.len() != 2 {
            return Err(format!("QLinear weight must be 2D, got {:?}", weight.shape));
        }
        let out_dim = weight.shape[0];
        let in_dim = weight.shape[1];
        if let Some(ref b) = bias {
            if b.len() != out_dim {
                return Err(format!("QLinear bias len {} != out_dim {}", b.len(), out_dim));
            }
        }
        Ok(Self { weight, bias, out_dim, in_dim })
    }

    /// Computes `y = x @ W^T + b` for `rows` input vectors (`x: [rows, in_dim]`, `y: [rows, out_dim]`).
    pub fn forward_rows(&self, x: &[f32], rows: usize, y: &mut [f32], qbuf: &mut QuantScratch) {
        debug_assert_eq!(x.len(), rows * self.in_dim);
        debug_assert!(y.len() >= rows * self.out_dim);
        match &self.weight.data {
            TensorData::Q8_0 { quants, scales } => {
                matmul_q8_0(x, rows, self.in_dim, quants, scales, self.bias.as_deref(), self.out_dim, y, qbuf);
            }
            TensorData::Q4_0 { quants, scales } => {
                matmul_q4_0(x, rows, self.in_dim, quants, scales, self.bias.as_deref(), self.out_dim, y, qbuf);
            }
            TensorData::F32(w) => {
                matmul_f32(x, rows, self.in_dim, w, self.bias.as_deref(), self.out_dim, y);
            }
        }
    }
}

/// Reusable scratch buffer for dynamic activation quantization (`f32 -> i8` per block of 32).
#[derive(Default, Debug)]
pub struct QuantScratch {
    pub x_q: Vec<i8>,
    pub x_s: Vec<f32>,
}

/// Quantizes `rows` input vectors of length `in_dim` (multiple of 32) into block-32 int8 + f32 scales.
fn quantize_activations_q8(x: &[f32], rows: usize, in_dim: usize, qbuf: &mut QuantScratch) {
    let blocks_per_row = in_dim / BLOCK_SIZE;
    qbuf.x_q.resize(rows * in_dim, 0);
    qbuf.x_s.resize(rows * blocks_per_row, 0.0);
    for r in 0..rows {
        let xr = &x[r * in_dim..(r + 1) * in_dim];
        let qr = &mut qbuf.x_q[r * in_dim..(r + 1) * in_dim];
        let sr = &mut qbuf.x_s[r * blocks_per_row..(r + 1) * blocks_per_row];
        for b in 0..blocks_per_row {
            let src = &xr[b * BLOCK_SIZE..(b + 1) * BLOCK_SIZE];
            let dst = &mut qr[b * BLOCK_SIZE..(b + 1) * BLOCK_SIZE];
            let mut max_abs = 0.0f32;
            for &v in src {
                let av = v.abs();
                if av > max_abs {
                    max_abs = av;
                }
            }
            let scale = max_abs / 127.0;
            sr[b] = scale;
            if scale > 0.0 {
                let inv = 1.0 / scale;
                for i in 0..BLOCK_SIZE {
                    dst[i] = (src[i] * inv).round().clamp(-127.0, 127.0) as i8;
                }
            } else {
                dst.fill(0);
            }
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
#[inline(always)]
fn dot_i8_block32(a: &[i8], b: &[i8]) -> i32 {
    use core::arch::wasm32::*;
    unsafe {
        let a0 = v128_load(a.as_ptr() as *const v128);
        let b0 = v128_load(b.as_ptr() as *const v128);
        let a1 = v128_load(a.as_ptr().add(16) as *const v128);
        let b1 = v128_load(b.as_ptr().add(16) as *const v128);

        // Extend i8x16 -> two i16x8 and use i32x4_dot_i16x8 (hardware pmaddwd / smlal)
        let p0 = i32x4_dot_i16x8(i16x8_extend_low_i8x16(a0), i16x8_extend_low_i8x16(b0));
        let p1 = i32x4_dot_i16x8(i16x8_extend_high_i8x16(a0), i16x8_extend_high_i8x16(b0));
        let p2 = i32x4_dot_i16x8(i16x8_extend_low_i8x16(a1), i16x8_extend_low_i8x16(b1));
        let p3 = i32x4_dot_i16x8(i16x8_extend_high_i8x16(a1), i16x8_extend_high_i8x16(b1));

        let sum = i32x4_add(i32x4_add(p0, p1), i32x4_add(p2, p3));
        i32x4_extract_lane::<0>(sum)
            + i32x4_extract_lane::<1>(sum)
            + i32x4_extract_lane::<2>(sum)
            + i32x4_extract_lane::<3>(sum)
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
#[inline(always)]
fn dot_i8_block32(a: &[i8], b: &[i8]) -> i32 {
    let mut s0 = 0i32;
    let mut s1 = 0i32;
    let mut s2 = 0i32;
    let mut s3 = 0i32;
    let mut i = 0;
    while i < BLOCK_SIZE {
        s0 += (a[i] as i32) * (b[i] as i32);
        s1 += (a[i + 1] as i32) * (b[i + 1] as i32);
        s2 += (a[i + 2] as i32) * (b[i + 2] as i32);
        s3 += (a[i + 3] as i32) * (b[i + 3] as i32);
        i += 4;
    }
    (s0 + s1) + (s2 + s3)
}

#[allow(clippy::too_many_arguments)]
fn matmul_q8_0(
    x: &[f32],
    rows: usize,
    in_dim: usize,
    w_q: &[i8],
    w_s: &[f32],
    bias: Option<&[f32]>,
    out_dim: usize,
    y: &mut [f32],
    qbuf: &mut QuantScratch,
) {
    let blocks = in_dim / BLOCK_SIZE;
    quantize_activations_q8(x, rows, in_dim, qbuf);
    let x_q = &qbuf.x_q;
    let x_s = &qbuf.x_s;

    // Tile 4 rows at a time to reuse each weight row across 4 inputs in L1 cache
    let mut r = 0;
    while r + 4 <= rows {
        let xq0 = &x_q[r * in_dim..(r + 1) * in_dim];
        let xq1 = &x_q[(r + 1) * in_dim..(r + 2) * in_dim];
        let xq2 = &x_q[(r + 2) * in_dim..(r + 3) * in_dim];
        let xq3 = &x_q[(r + 3) * in_dim..(r + 4) * in_dim];
        let xs0 = &x_s[r * blocks..(r + 1) * blocks];
        let xs1 = &x_s[(r + 1) * blocks..(r + 2) * blocks];
        let xs2 = &x_s[(r + 2) * blocks..(r + 3) * blocks];
        let xs3 = &x_s[(r + 3) * blocks..(r + 4) * blocks];

        for o in 0..out_dim {
            let bval = bias.map_or(0.0, |b| b[o]);
            let mut a0 = bval;
            let mut a1 = bval;
            let mut a2 = bval;
            let mut a3 = bval;
            let wq_row = &w_q[o * in_dim..(o + 1) * in_dim];
            let ws_row = &w_s[o * blocks..(o + 1) * blocks];
            for blk in 0..blocks {
                let off = blk * BLOCK_SIZE;
                let wb = &wq_row[off..off + BLOCK_SIZE];
                let ws = ws_row[blk];
                a0 += (dot_i8_block32(&xq0[off..off + BLOCK_SIZE], wb) as f32) * (xs0[blk] * ws);
                a1 += (dot_i8_block32(&xq1[off..off + BLOCK_SIZE], wb) as f32) * (xs1[blk] * ws);
                a2 += (dot_i8_block32(&xq2[off..off + BLOCK_SIZE], wb) as f32) * (xs2[blk] * ws);
                a3 += (dot_i8_block32(&xq3[off..off + BLOCK_SIZE], wb) as f32) * (xs3[blk] * ws);
            }
            y[r * out_dim + o] = a0;
            y[(r + 1) * out_dim + o] = a1;
            y[(r + 2) * out_dim + o] = a2;
            y[(r + 3) * out_dim + o] = a3;
        }
        r += 4;
    }

    while r < rows {
        let xqr = &x_q[r * in_dim..(r + 1) * in_dim];
        let xsr = &x_s[r * blocks..(r + 1) * blocks];
        let yr = &mut y[r * out_dim..(r + 1) * out_dim];
        for o in 0..out_dim {
            let mut acc = bias.map_or(0.0, |b| b[o]);
            let wq_row = &w_q[o * in_dim..(o + 1) * in_dim];
            let ws_row = &w_s[o * blocks..(o + 1) * blocks];
            for blk in 0..blocks {
                let off = blk * BLOCK_SIZE;
                let dp = dot_i8_block32(&xqr[off..off + BLOCK_SIZE], &wq_row[off..off + BLOCK_SIZE]);
                acc += (dp as f32) * (xsr[blk] * ws_row[blk]);
            }
            yr[o] = acc;
        }
        r += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn matmul_q4_0(
    x: &[f32],
    rows: usize,
    in_dim: usize,
    w_q: &[u8],
    w_s: &[f32],
    bias: Option<&[f32]>,
    out_dim: usize,
    y: &mut [f32],
    qbuf: &mut QuantScratch,
) {
    let blocks = in_dim / BLOCK_SIZE;
    let half_in = in_dim / 2;
    quantize_activations_q8(x, rows, in_dim, qbuf);
    let x_q = &qbuf.x_q;
    let x_s = &qbuf.x_s;
    let mut w_unpacked = [0i8; BLOCK_SIZE];

    let mut r = 0;
    while r + 4 <= rows {
        let xq0 = &x_q[r * in_dim..(r + 1) * in_dim];
        let xq1 = &x_q[(r + 1) * in_dim..(r + 2) * in_dim];
        let xq2 = &x_q[(r + 2) * in_dim..(r + 3) * in_dim];
        let xq3 = &x_q[(r + 3) * in_dim..(r + 4) * in_dim];
        let xs0 = &x_s[r * blocks..(r + 1) * blocks];
        let xs1 = &x_s[(r + 1) * blocks..(r + 2) * blocks];
        let xs2 = &x_s[(r + 2) * blocks..(r + 3) * blocks];
        let xs3 = &x_s[(r + 3) * blocks..(r + 4) * blocks];
        for o in 0..out_dim {
            let b0 = bias.map_or(0.0, |b| b[o]);
            let (mut a0, mut a1, mut a2, mut a3) = (b0, b0, b0, b0);
            let wq_row = &w_q[o * half_in..(o + 1) * half_in];
            let ws_row = &w_s[o * blocks..(o + 1) * blocks];
            for blk in 0..blocks {
                let wb = &wq_row[blk * 16..(blk + 1) * 16];
                for i in 0..16 {
                    let byte = wb[i];
                    w_unpacked[i * 2] = ((byte & 0x0F) as i8) - 8;
                    w_unpacked[i * 2 + 1] = (((byte >> 4) & 0x0F) as i8) - 8;
                }
                let off = blk * BLOCK_SIZE;
                let ws = ws_row[blk];
                a0 += (dot_i8_block32(&xq0[off..off + BLOCK_SIZE], &w_unpacked) as f32) * (xs0[blk] * ws);
                a1 += (dot_i8_block32(&xq1[off..off + BLOCK_SIZE], &w_unpacked) as f32) * (xs1[blk] * ws);
                a2 += (dot_i8_block32(&xq2[off..off + BLOCK_SIZE], &w_unpacked) as f32) * (xs2[blk] * ws);
                a3 += (dot_i8_block32(&xq3[off..off + BLOCK_SIZE], &w_unpacked) as f32) * (xs3[blk] * ws);
            }
            y[r * out_dim + o] = a0;
            y[(r + 1) * out_dim + o] = a1;
            y[(r + 2) * out_dim + o] = a2;
            y[(r + 3) * out_dim + o] = a3;
        }
        r += 4;
    }
    while r < rows {
        let xqr = &x_q[r * in_dim..(r + 1) * in_dim];
        let xsr = &x_s[r * blocks..(r + 1) * blocks];
        let yr = &mut y[r * out_dim..(r + 1) * out_dim];
        for o in 0..out_dim {
            let mut acc = bias.map_or(0.0, |b| b[o]);
            let wq_row = &w_q[o * half_in..(o + 1) * half_in];
            let ws_row = &w_s[o * blocks..(o + 1) * blocks];
            for blk in 0..blocks {
                let wb = &wq_row[blk * 16..(blk + 1) * 16];
                for i in 0..16 {
                    let byte = wb[i];
                    w_unpacked[i * 2] = ((byte & 0x0F) as i8) - 8;
                    w_unpacked[i * 2 + 1] = (((byte >> 4) & 0x0F) as i8) - 8;
                }
                let off = blk * BLOCK_SIZE;
                let dp = dot_i8_block32(&xqr[off..off + BLOCK_SIZE], &w_unpacked);
                acc += (dp as f32) * (xsr[blk] * ws_row[blk]);
            }
            yr[o] = acc;
        }
        r += 1;
    }
}

#[inline(always)]
pub fn dot_f32(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), b.len());
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    {
        use core::arch::wasm32::*;
        let n = a.len();
        let mut i = 0;
        let mut acc = f32x4_splat(0.0);
        unsafe {
            while i + 4 <= n {
                let va = v128_load(a.as_ptr().add(i) as *const v128);
                let vb = v128_load(b.as_ptr().add(i) as *const v128);
                acc = f32x4_add(acc, f32x4_mul(va, vb));
                i += 4;
            }
        }
        let mut sum = f32x4_extract_lane::<0>(acc)
            + f32x4_extract_lane::<1>(acc)
            + f32x4_extract_lane::<2>(acc)
            + f32x4_extract_lane::<3>(acc);
        while i < n {
            sum += a[i] * b[i];
            i += 1;
        }
        sum
    }
    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    {
        let mut s0 = 0.0f32;
        let mut s1 = 0.0f32;
        let mut s2 = 0.0f32;
        let mut s3 = 0.0f32;
        let n = a.len();
        let mut i = 0;
        while i + 4 <= n {
            s0 += a[i] * b[i];
            s1 += a[i + 1] * b[i + 1];
            s2 += a[i + 2] * b[i + 2];
            s3 += a[i + 3] * b[i + 3];
            i += 4;
        }
        let mut s = (s0 + s1) + (s2 + s3);
        while i < n {
            s += a[i] * b[i];
            i += 1;
        }
        s
    }
}

fn matmul_f32(
    x: &[f32],
    rows: usize,
    in_dim: usize,
    w: &[f32],
    bias: Option<&[f32]>,
    out_dim: usize,
    y: &mut [f32],
) {
    for r in 0..rows {
        let xr = &x[r * in_dim..(r + 1) * in_dim];
        let yr = &mut y[r * out_dim..(r + 1) * out_dim];
        for o in 0..out_dim {
            let wr = &w[o * in_dim..(o + 1) * in_dim];
            yr[o] = bias.map_or(0.0, |b| b[o]) + dot_f32(xr, wr);
        }
    }
}

#[inline(always)]
pub fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

#[inline(always)]
pub fn gelu_tanh(x: f32) -> f32 {
    const K: f32 = 0.797_884_6;
    0.5 * x * (1.0 + (K * (x + 0.044_715 * x * x * x)).tanh())
}

#[inline(always)]
pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// RMSNorm (`eps = 1e-6`, matching `model.py::RMSNorm`) over `rows` vectors of length `dim`.
pub fn rmsnorm_rows(x: &[f32], weight: &[f32], rows: usize, dim: usize, out: &mut [f32]) {
    const EPS: f32 = 1e-6;
    for r in 0..rows {
        let src = &x[r * dim..(r + 1) * dim];
        let dst = &mut out[r * dim..(r + 1) * dim];
        let mean_sq = dot_f32(src, src) / (dim as f32);
        let inv = 1.0 / (mean_sq + EPS).sqrt();
        for i in 0..dim {
            dst[i] = src[i] * inv * weight[i];
        }
    }
}

/// LayerNorm (`eps = 1e-5`, matching PyTorch `nn.LayerNorm`) over `rows` vectors of length `dim`.
pub fn layernorm_rows(x: &[f32], weight: &[f32], bias: &[f32], rows: usize, dim: usize, out: &mut [f32]) {
    const EPS: f32 = 1e-5;
    for r in 0..rows {
        let src = &x[r * dim..(r + 1) * dim];
        let dst = &mut out[r * dim..(r + 1) * dim];
        let mut sum = 0.0f32;
        for &v in src {
            sum += v;
        }
        let mean = sum / (dim as f32);
        let mut var = 0.0f32;
        for &v in src {
            let d = v - mean;
            var += d * d;
        }
        let inv = 1.0 / (var / (dim as f32) + EPS).sqrt();
        for i in 0..dim {
            dst[i] = (src[i] - mean) * inv * weight[i] + bias[i];
        }
    }
}

/// Computes `silu(gate) * up` for `rows` rows of concatenated `[gate (ff), up (ff)]` into `[rows, ff]`.
pub fn swiglu_split(w12_out: &[f32], rows: usize, ff: usize, out: &mut [f32]) {
    let stride = 2 * ff;
    for r in 0..rows {
        let src = &w12_out[r * stride..(r + 1) * stride];
        let dst = &mut out[r * ff..(r + 1) * ff];
        for i in 0..ff {
            dst[i] = silu(src[i]) * src[ff + i];
        }
    }
}

/// Converts HL-Gauss categorical value logits `[K]` into scalar logit `ln(mu / (1 - mu))` matching `model.py::hl_gauss_to_logit`.
pub fn hl_gauss_to_logit(v_logits: &[f32]) -> f32 {
    let k = v_logits.len();
    if k == 0 {
        return 0.0;
    }
    if k == 1 {
        return v_logits[0];
    }
    let max_v = v_logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut denom = 0.0f32;
    let mut num = 0.0f32;
    let inv_km1 = 1.0 / ((k - 1) as f32);
    for (i, &lv) in v_logits.iter().enumerate() {
        let e = (lv - max_v).exp();
        denom += e;
        num += e * ((i as f32) * inv_km1);
    }
    let mu = (num / denom.max(1e-12)).clamp(1e-5, 1.0 - 1e-5);
    (mu / (1.0 - mu)).ln()
}

/// Multi-head scaled dot-product attention with per-head QK-RMSNorm (`TxV2`/`TxV3`).
///
/// - `q`: `[q_len, d]`
/// - `k`: `[kv_len, d]`
/// - `v`: `[kv_len, d]`
/// - `bias`: optional `[heads, q_len, kv_len]` additive attention mask/bias (or `-inf` for masked positions)
/// - `out`: `[q_len, d]`
#[allow(clippy::too_many_arguments)]
pub fn multi_head_attn_qk(
    q: &[f32],
    k: &[f32],
    v: &[f32],
    q_norm: &[f32],
    k_norm: &[f32],
    q_len: usize,
    kv_len: usize,
    heads: usize,
    head_dim: usize,
    bias: Option<&[f32]>,
    kv_mask: &[bool],
    out: &mut [f32],
    scores_buf: &mut Vec<f32>,
    qn_buf: &mut Vec<f32>,
    kn_buf: &mut Vec<f32>,
) {
    let d = heads * head_dim;
    let scale = 1.0 / (head_dim as f32).sqrt();
    qn_buf.resize(q_len * d, 0.0);
    kn_buf.resize(kv_len * d, 0.0);
    rmsnorm_rows(q, q_norm, q_len * heads, head_dim, qn_buf);
    rmsnorm_rows(k, k_norm, kv_len * heads, head_dim, kn_buf);

    out[..q_len * d].fill(0.0);
    scores_buf.resize(kv_len, 0.0);

    for h in 0..heads {
        let h_off = h * head_dim;
        for qi in 0..q_len {
            let qv = &qn_buf[qi * d + h_off..qi * d + h_off + head_dim];
            let mut max_s = f32::NEG_INFINITY;
            for ki in 0..kv_len {
                let s = if !kv_mask[ki] {
                    f32::NEG_INFINITY
                } else {
                    let kv = &kn_buf[ki * d + h_off..ki * d + h_off + head_dim];
                    let b = bias.map_or(0.0, |bm| bm[(h * q_len + qi) * kv_len + ki]);
                    dot_f32(qv, kv) * scale + b
                };
                scores_buf[ki] = s;
                if s > max_s {
                    max_s = s;
                }
            }
            if max_s.is_infinite() && max_s < 0.0 {
                continue;
            }
            let mut denom = 0.0f32;
            for ki in 0..kv_len {
                let w = if scores_buf[ki] == f32::NEG_INFINITY {
                    0.0
                } else {
                    (scores_buf[ki] - max_s).exp()
                };
                scores_buf[ki] = w;
                denom += w;
            }
            let inv_d = if denom > 0.0 { 1.0 / denom } else { 0.0 };
            let dst = &mut out[qi * d + h_off..qi * d + h_off + head_dim];
            for ki in 0..kv_len {
                let w = scores_buf[ki] * inv_d;
                if w == 0.0 {
                    continue;
                }
                let vv = &v[ki * d + h_off..ki * d + h_off + head_dim];
                for j in 0..head_dim {
                    dst[j] += w * vv[j];
                }
            }
        }
    }
}
