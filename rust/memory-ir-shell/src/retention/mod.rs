//! Retention, withdrawal, redaction, and deletion application shell.
//!
//! Deterministic core policy decides. This shell fences dependent routes,
//! disables the affected subjects, removes payload copies through per-location
//! adapters, and records only observed outcomes. It grants no legal authority
//! and makes no unlearning claim.

mod evidence;
mod flow;
mod gate;
mod labels;
mod ports;
mod removal;
#[cfg(test)]
mod retries;
#[cfg(test)]
mod test_support;
mod withdrawal;

/// Bounded deterministic retention campaign and direct controls.
pub mod fixture;

pub use evidence::{Effect, Receipt, Status, Tombstone};
pub use flow::{Outcome, Request, Unrecorded, execute, record_unrecorded};
pub(crate) use flow::{execute_new, prior_outcome};
pub use ports::{
    DeletionOutcome, DeletionRequest, DisableObservation, DisablePort, FenceObservation,
    ReceiptPort, RemovalObservation, RemovalPort, RouteFencePort, Subject, WithdrawalObservation,
    WithdrawalPort, WithdrawalRequest,
};

/// Shell failure during one retention operation.
#[derive(Debug)]
pub enum Failure {
    /// The deterministic core rejected structurally invalid input.
    Domain(neural_stream_memory_ir_core::retention::Error),
    /// The receipt adapter failed to read the prior receipt of a retry
    /// identity, before any other adapter call.
    ReceiptAdapter,
    /// The operation ran and built its receipt, but the receipt adapter did
    /// not record it, so every effect the receipt names already happened.
    /// Running the operation again would repeat them, or observe the source
    /// or copies they changed and record another outcome: record the carried
    /// receipt with [`record_unrecorded`] instead.
    Unrecorded(Unrecorded),
    /// A retry identity was reused for different request facts.
    ConflictingRetry,
    /// [`record_unrecorded`] found another receipt than the one it was given
    /// under its retry identity, recorded by another run of the same request
    /// or by another request. Nothing was recorded, and the given receipt,
    /// whose effects happened, comes back here.
    ConflictingReceipt(Unrecorded),
    /// An adapter observation did not bind the requested subject, or a
    /// governed vault's inventory or the global location observation would
    /// change the request facts that the request identity names (a copy or
    /// location left out, or a contradicted complete-inventory claim).
    ObservationMismatch,
    /// Fixture construction or serialization failed.
    Fixture,
}

impl core::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "memory retention failure: {self:?}")
    }
}

impl std::error::Error for Failure {}

impl From<neural_stream_memory_ir_core::retention::Error> for Failure {
    fn from(value: neural_stream_memory_ir_core::retention::Error) -> Self {
        Self::Domain(value)
    }
}
