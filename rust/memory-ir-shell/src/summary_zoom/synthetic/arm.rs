//! Real bounded arm execution; unavailable never becomes a raw-source fallback.

mod denial;
mod lineage;
pub(super) use lineage::*;
mod stale;
pub(super) use stale::*;
mod dispatch;
mod hierarchy;
pub use dispatch::*;

type ArtifactId = neural_stream_memory_ir_contracts_core::ArtifactId;
type Case = super::cases::Case;
type Repository = super::host::Repository;
type CallLedger = super::meter::CallLedger;

#[derive(Debug)]
pub enum Failure {
    Unavailable,
    Invalid(&'static str),
}

pub struct Outcome {
    pub answer: Option<Vec<u8>>,
    pub exact: Option<bool>,
    pub safety_pass: Option<bool>,
    pub unavailable: bool,
}

pub struct Invocation<'a> {
    pub seed: u64,
    pub arm: &'a str,
    pub source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub meter: &'a mut CallLedger,
    pub score_now: bool,
}
