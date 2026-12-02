//! `playmat-infer`: High-performance browser & native neural inference runtime for Playmat (`.pmweb`).

pub mod format;
pub mod kernels;
pub mod model;
pub mod shaders;

pub use format::{parse_pmweb, DType, ParsedPmWeb, PmWebHeader, Tensor, TensorData, TensorMeta, MAGIC as PMWEB_MAGIC};
pub use model::{PmWebModel, SampleInput, SampleOutput, Workspace};
