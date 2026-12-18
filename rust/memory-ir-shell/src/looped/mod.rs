//! Ouro looped-language-model shell adapter for the learned memory-patch proposal port.
//!
//! The shell owns source observation, custom-code loading, tokenization,
//! tensors, devices, recurrent execution, caches, clocks, cancellation, and
//! decoding. Only typed candidate patches and typed step observations cross
//! into the deterministic core. The adapter stays inactive unless a completed
//! decision and exact source admission select it.

mod composition;
/// Deterministic fake runtime, samples, controls, and campaign.
pub mod fixture;
mod ouro;
mod ports;
/// Decode model candidates into the existing typed patch compiler.
pub mod validation;

pub use composition::{Selected, Wiring, select};
pub use ouro::{Proposer, Record, Settings, account};
pub use ports::{
    Decoded, GenerationObservation, GenerationPort, GenerationRequest, PrivatePayload, RuntimeFault,
};
