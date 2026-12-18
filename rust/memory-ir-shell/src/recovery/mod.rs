//! Backup, restore, replica, fencing, failover, and copy-retention shell.
//!
//! The deterministic core decides. This shell owns backup, restore, replica,
//! fencing, failover, copy, and receipt ports, stages restores in isolation,
//! publishes only through a current authority binding, and records only
//! observed outcomes. A plan is never reported as an executed effect, backup
//! presence never authorizes failover, and no metric becomes a service
//! guarantee.

mod evidence;
mod flow;
mod labels;
mod ports;
mod promotion;
mod staging;

/// Bounded deterministic disaster-recovery drill campaign.
pub mod fixture;

pub use evidence::{Effect, Receipt, Status};
pub use flow::erasure::execute_propagation;
pub use flow::{
    BackupRequest, Outcome, PropagationRequest, ReplicaRequest, Retry, Unrecorded, execute_backup,
    execute_replica, record_unrecorded,
};
pub use ports::{
    BackupObservation, BackupPort, CopyEnumeration, CopyPort, FailoverPort, FencingObservation,
    FencingPort, ObservationClass, ReceiptPort, ReplicaPort, RestorePort, RestoreStageRequest,
    RoleObservation, StagingObservation,
};
pub use promotion::{FailoverRequest, execute_failover};
pub use staging::{RestoreRequest, execute_restore};

/// Shell failure during one recovery operation.
#[derive(Debug)]
pub enum Failure {
    /// The deterministic core rejected structurally invalid input.
    Domain(neural_stream_memory_ir_core::recovery::Error),
    /// A recovery adapter failed. The effect may have occurred.
    PortAdapter,
    /// The receipt adapter failed to read the prior receipt of a retry
    /// identity, before any other adapter call.
    ReceiptAdapter,
    /// The operation ran and sealed its receipt, but the receipt adapter did
    /// not record it, so every effect the receipt names already happened.
    /// Running the operation again would repeat them, and a restore run again
    /// would move the active pointer back over any epoch published since:
    /// record the carried receipt with [`record_unrecorded`] instead.
    Unrecorded(Unrecorded),
    /// A retry identity was reused for different request facts.
    ConflictingRetry,
    /// [`record_unrecorded`] found another receipt than the one it was given
    /// under its retry identity, recorded by another run of the same request
    /// or by another request. Nothing was recorded, and the given receipt,
    /// whose effects happened, comes back here.
    ConflictingReceipt(Unrecorded),
    /// An adapter observation did not bind the requested subject, or it
    /// reported a fact its port does not observe, such as a copy outcome in
    /// a copy enumeration.
    ObservationMismatch,
    /// An adapter passed an infrastructure type into the domain boundary.
    InfrastructureType,
    /// Fixture construction or serialization failed.
    Fixture,
}

impl core::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "memory recovery failure: {self:?}")
    }
}

impl std::error::Error for Failure {}

impl From<neural_stream_memory_ir_core::recovery::Error> for Failure {
    fn from(value: neural_stream_memory_ir_core::recovery::Error) -> Self {
        Self::Domain(value)
    }
}
