//! Bounded scalar product codec and actor-owned tensor interpretation.
//!
//! Numerical consistency never supplies producer authentication or authority.

mod codec;
mod wire;

pub mod lowering;

pub use codec::{Artifact, Decoded, decode, interpret, output_contract};
pub use wire::{Error, TENSOR_LIMIT_BYTES, TRANSCRIPT_LIMIT_BYTES};
