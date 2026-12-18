//! Integrated memory-compiler pilot shell.
//!
//! One visible composition root selects every adapter by exact admitted
//! identity and owns one shared simulated host. The pilot then drives the
//! existing stage flows (evidence admission, candidate patching, conflict
//! policy, atomic commit, snapshot-bound query, task image, runtime
//! coordination, typed skill and parametric adapter routing, invalidation,
//! quiescence disablement, and rollback) in one content-bound chain. The pure
//! `pilot` core binds every stage to its observed predecessor, admits every
//! protected effect, classifies crash recovery, and selects matched arms. All
//! adapters are controlled fixtures; nothing here claims production readiness.

mod simulator;
mod stages;
mod trial;
mod wiring;

pub use simulator::{Effects, Fault};
pub use stages::{CLAIM_ARTIFACT, Control, RollbackRow, Run, StageRow};
pub use trial::{
    ArmRow, BindingRow, Campaign, CompositionRow, ControlRow, CrashRow, EffectRow, EvaluationRow,
    INCOMPLETE, NON_CLAIMS, PositiveRow, RECEIPT_SCHEMA, Receipt, SCHEMA, StageEffect, VERIFIED,
    evaluate,
};
pub use wiring::{ADAPTERS, Root, compose, declaration, run_path, run_until};

/// Shell failure outside deterministic core decisions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Startup composition failed before any memory I/O.
    Composition(neural_stream_memory_ir_core::pilot::CompositionError),
    /// A frozen fixture input failed its own validation.
    Fixture(&'static str),
    /// Receipt or campaign encoding failed.
    Encoding,
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "memory compiler pilot failure: {self:?}")
    }
}

impl std::error::Error for Error {}

/// Fixed deterministic fixture identity.
#[must_use]
pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Fixed deterministic fixture epoch.
#[must_use]
pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(byte))
}

/// Domain-separated BLAKE3 identity over fixed-width identities.
#[must_use]
pub fn bind(
    domain: &str,
    parts: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    for part in parts {
        hasher.update(&part.digest_bytes());
    }
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *hasher.finalize().as_bytes(),
    )
}

/// Hash domain separating one family of text-label identities from every other.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Domain(pub &'static str);

impl Domain {
    /// Domain-separated BLAKE3 identity of one text label.
    #[must_use]
    pub fn named(self, label: &str) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        let mut hasher = blake3::Hasher::new();
        hasher.update(self.0.as_bytes());
        hasher.update(&[0]);
        hasher.update(label.as_bytes());
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *hasher.finalize().as_bytes(),
        )
    }
}

/// BLAKE3 identity of one serialized observation.
///
/// # Errors
///
/// Returns [`Error::Encoding`] when the value cannot be serialized.
pub fn observed(
    value: &impl serde::Serialize,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, Error> {
    let bytes = serde_json::to_vec(value).map_err(|_error| Error::Encoding)?;
    Ok(
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(&bytes).as_bytes(),
        ),
    )
}

/// Whether one identity is the all-zero placeholder.
#[must_use]
pub fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

/// Lowercase hexadecimal text of one identity.
#[must_use]
pub fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
