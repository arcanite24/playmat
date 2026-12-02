//! Zero-copy `pmweb-v1` binary model format parser (`PMWB` magic + JSON header + 16-byte aligned tensor arena).

use serde::Deserialize;
use std::collections::HashMap;

pub const MAGIC: &[u8; 4] = b"PMWB";
pub const FORMAT_VERSION: u32 = 1;
pub const BLOCK_SIZE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DType {
    F32,
    #[serde(rename = "q8_0")]
    Q8_0,
    #[serde(rename = "q4_0")]
    Q4_0,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TensorMeta {
    pub name: String,
    pub dtype: DType,
    pub shape: Vec<usize>,
    pub offset: usize,
    pub bytes: usize,
    #[serde(default, rename = "scalesOffset")]
    pub scales_offset: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PmWebHeader {
    pub format: String,
    pub arch: String,
    #[serde(rename = "obsVersion")]
    pub obs_version: u32,
    pub quant: String,
    pub cfg: serde_json::Value,
    #[serde(default)]
    pub meta: serde_json::Value,
    pub tensors: Vec<TensorMeta>,
}

/// Decoded tensor storage owned by a loaded model.
#[derive(Clone, Debug)]
pub enum TensorData {
    F32(Vec<f32>),
    /// Split-plane Q8_0: `[rows, cols]` where `cols % 32 == 0`.
    /// `quants` has `rows * cols` i8 values; `scales` has `rows * (cols / 32)` f32 scales (decoded from f16 once at load).
    Q8_0 {
        quants: Vec<i8>,
        scales: Vec<f32>,
    },
    /// Split-plane Q4_0: `[rows, cols]` where `cols % 32 == 0`.
    /// `quants` has `rows * cols / 2` packed u8 bytes (lo nibble = even, hi nibble = odd, signed = nibble - 8).
    Q4_0 {
        quants: Vec<u8>,
        scales: Vec<f32>,
    },
}

#[derive(Clone, Debug)]
pub struct Tensor {
    pub shape: Vec<usize>,
    pub data: TensorData,
}

impl Tensor {
    pub fn as_f32(&self) -> Result<&[f32], String> {
        match &self.data {
            TensorData::F32(v) => Ok(v),
            _ => Err("expected f32 tensor".into()),
        }
    }

    /// Dequantizes a single row `row_idx` of a 2D `[rows, cols]` tensor into `out` (resized to `cols`).
    #[inline]
    pub fn read_row(&self, row_idx: usize, out: &mut [f32]) {
        let cols = self.shape[1];
        debug_assert_eq!(out.len(), cols);
        match &self.data {
            TensorData::F32(v) => {
                let start = row_idx * cols;
                out.copy_from_slice(&v[start..start + cols]);
            }
            TensorData::Q8_0 { quants, scales } => {
                let blocks = cols / BLOCK_SIZE;
                let q_base = row_idx * cols;
                let s_base = row_idx * blocks;
                for b in 0..blocks {
                    let s = scales[s_base + b];
                    let qb = &quants[q_base + b * BLOCK_SIZE..q_base + (b + 1) * BLOCK_SIZE];
                    let ob = &mut out[b * BLOCK_SIZE..(b + 1) * BLOCK_SIZE];
                    for i in 0..BLOCK_SIZE {
                        ob[i] = qb[i] as f32 * s;
                    }
                }
            }
            TensorData::Q4_0 { quants, scales } => {
                let blocks = cols / BLOCK_SIZE;
                let q_base = row_idx * (cols / 2);
                let s_base = row_idx * blocks;
                for b in 0..blocks {
                    let s = scales[s_base + b];
                    let qb = &quants[q_base + b * 16..q_base + (b + 1) * 16];
                    let ob = &mut out[b * BLOCK_SIZE..(b + 1) * BLOCK_SIZE];
                    for i in 0..16 {
                        let byte = qb[i];
                        let lo = ((byte & 0x0F) as i32) - 8;
                        let hi = (((byte >> 4) & 0x0F) as i32) - 8;
                        ob[i * 2] = lo as f32 * s;
                        ob[i * 2 + 1] = hi as f32 * s;
                    }
                }
            }
        }
    }
}

/// Fast IEEE 754 binary16 -> binary32 conversion (no external crate needed, exact on normals/subnormals/zero).
#[inline(always)]
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = (bits >> 10) & 0x1F;
    let frac = (bits & 0x03FF) as u32;
    if exp == 0 {
        if frac == 0 {
            return f32::from_bits(sign);
        }
        // subnormal
        let mut e: i32 = -14;
        let mut m = frac;
        while (m & 0x0400) == 0 {
            m <<= 1;
            e -= 1;
        }
        m &= 0x03FF;
        let f32_exp = ((e + 127) as u32) << 23;
        return f32::from_bits(sign | f32_exp | (m << 13));
    }
    if exp == 31 {
        return f32::from_bits(sign | 0x7F80_0000 | (frac << 13));
    }
    let f32_exp = ((exp as u32) + 112) << 23;
    f32::from_bits(sign | f32_exp | (frac << 13))
}

/// Parsed `.pmweb` bundle with header metadata and decoded tensors keyed by name.
pub struct ParsedPmWeb {
    pub header: PmWebHeader,
    pub tensors: HashMap<String, Tensor>,
}

pub fn parse_pmweb(bytes: &[u8]) -> Result<ParsedPmWeb, String> {
    if bytes.len() < 16 {
        return Err("pmweb buffer too short".into());
    }
    if &bytes[0..4] != MAGIC {
        return Err("invalid pmweb magic (expected PMWB)".into());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != FORMAT_VERSION {
        return Err(format!("unsupported pmweb version {version}"));
    }
    let hdr_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let hdr_end = 16usize.checked_add(hdr_len).ok_or("pmweb header length overflow")?;
    if hdr_end > bytes.len() {
        return Err("pmweb header extends past buffer".into());
    }
    let header: PmWebHeader =
        serde_json::from_slice(&bytes[16..hdr_end]).map_err(|e| format!("pmweb header json: {e}"))?;
    let arena_start = (hdr_end + 15) & !15;
    if arena_start > bytes.len() {
        return Err("pmweb arena start past buffer".into());
    }
    let arena = &bytes[arena_start..];
    let mut tensors = HashMap::with_capacity(header.tensors.len());

    for meta in &header.tensors {
        let end = meta.offset.checked_add(meta.bytes).ok_or("tensor offset overflow")?;
        if end > arena.len() {
            return Err(format!("tensor {} extends past arena", meta.name));
        }
        let slice = &arena[meta.offset..end];
        let numel: usize = meta.shape.iter().copied().product();
        let data = match meta.dtype {
            DType::F32 => {
                if slice.len() != numel * 4 {
                    return Err(format!("f32 tensor {} byte count mismatch", meta.name));
                }
                let mut out = Vec::with_capacity(numel);
                for chunk in slice.chunks_exact(4) {
                    out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
                TensorData::F32(out)
            }
            DType::Q8_0 => {
                let n_blocks = numel / BLOCK_SIZE;
                let q_len = numel;
                let s_off = meta.scales_offset;
                if s_off < q_len || s_off + n_blocks * 2 > slice.len() {
                    return Err(format!("q8_0 tensor {} layout mismatch", meta.name));
                }
                let quants: Vec<i8> = slice[..q_len].iter().map(|&b| b as i8).collect();
                let mut scales = Vec::with_capacity(n_blocks);
                for chunk in slice[s_off..s_off + n_blocks * 2].chunks_exact(2) {
                    scales.push(f16_to_f32(u16::from_le_bytes([chunk[0], chunk[1]])));
                }
                TensorData::Q8_0 { quants, scales }
            }
            DType::Q4_0 => {
                let n_blocks = numel / BLOCK_SIZE;
                let q_len = numel / 2;
                let s_off = meta.scales_offset;
                if s_off < q_len || s_off + n_blocks * 2 > slice.len() {
                    return Err(format!("q4_0 tensor {} layout mismatch", meta.name));
                }
                let quants = slice[..q_len].to_vec();
                let mut scales = Vec::with_capacity(n_blocks);
                for chunk in slice[s_off..s_off + n_blocks * 2].chunks_exact(2) {
                    scales.push(f16_to_f32(u16::from_le_bytes([chunk[0], chunk[1]])));
                }
                TensorData::Q4_0 { quants, scales }
            }
        };
        tensors.insert(meta.name.clone(), Tensor { shape: meta.shape.clone(), data });
    }

    Ok(ParsedPmWeb { header, tensors })
}
