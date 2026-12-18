//! Memory-compiler deployment operations shell.
//!
//! One visible composition root admits the reviewed deployment profile through
//! the pure `operations` core before any adapter is used. Application-owned
//! ports obtain credential, revocation, key-status, rollout, operator, and
//! observation facts; controlled fake adapters stand in for every external
//! owner. Signing keys stay in external custody: the shell only forwards a
//! core-issued permit to the signer port and never holds key material. Incident
//! drills exercise quarantine, fencing, revocation, restore through the
//! archived recovery contract, rollback, route disablement, and evidence
//! export; a runbook action remains a plan until the shell observes execution.
//! Nothing here claims availability, a service-level objective, or custody.

mod drills;
mod fakes;
mod interfaces;
mod rehearsal;
mod wiring;

pub use drills::{
    Acted, Candidate, Desk, Emitted, Expanded, FencingAction, Protected, Protection, RestoreAction,
    RollbackAction, UnrecordedReceipt, act, emit, expand, join_all, protect, record_settled,
};
pub use fakes::{
    Collector, Console, Custody, Feed, Fencer, Ledger, Restorer, Switchboard, Writer, staged,
};
pub use interfaces::{
    ActionReceipt, CredentialFactPort, CredentialObservation, FactClass, ObservationPort,
    OperatorActionPort, ReceiptPort, RevocationFactPort, RevocationObservation, RolloutPort,
    Signature, SignerPort,
};
pub use rehearsal::{
    Campaign, ControlRow, CoverageRow, DeploymentRow, ExportRow, INCOMPLETE, IncidentRow,
    IndicatorRow, NON_CLAIMS, PositiveRow, RECEIPT_SCHEMA, Receipt, SCHEMA, SampleRow, ServiceRow,
    ThresholdRow, VERIFIED, evaluate,
};
pub use wiring::{Adapters, Refusal, Root, compose};

/// Shell failure outside deterministic core decisions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Startup composition failed before any repository operation.
    Composition(neural_stream_memory_ir_core::operations::CompositionError),
    /// An adapter passed an infrastructure value toward the policy core.
    InfrastructureValue,
    /// A port failed; the effect may have occurred.
    Port(crate::materialization::PortFailure),
    /// An incident action's port ran and settled, but the receipt port did not
    /// record its settled receipt.
    ///
    /// The request was recorded with its `Planned` receipt before the port
    /// ran, so [`act`] replays it without running the port again. Pass the
    /// payload to [`record_settled`] to record the settled receipt.
    ReceiptUnrecorded(Box<UnrecordedReceipt>),
    /// A frozen fixture input failed its own validation.
    Fixture(&'static str),
    /// Receipt or campaign encoding failed.
    Encoding,
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "memory operations failure: {self:?}")
    }
}

impl std::error::Error for Error {}

/// Fixed deterministic fixture identity.
#[must_use]
pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// BLAKE3 identity of one serialized value.
///
/// # Errors
///
/// Returns [`Error::Encoding`] when the value cannot be serialized.
pub fn digest(value: &impl serde::Serialize) -> Result<String, Error> {
    let bytes = serde_json::to_vec(value).map_err(|_error| Error::Encoding)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

/// Lowercase hexadecimal text of one identity.
#[must_use]
pub fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

/// Debug label of one core value, used for stable report text.
#[must_use]
pub fn label(value: &impl core::fmt::Debug) -> String {
    format!("{value:?}")
}
