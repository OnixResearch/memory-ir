//! Deterministic adapter, corpus, evaluation, and promotion campaign.

mod adapter;
mod controls;
mod model;
mod run;
/// Deterministic proposer and validation inputs.
pub mod sample;
/// Frozen corpus, matched baselines, and promotion adapter inputs.
pub mod study;

pub use adapter::Proposer;
pub use model::{Campaign, Control};
pub use run::evaluate;
