//! Pure backup, restore, replica, fencing, failover, and copy-retention policy.
//!
//! The module receives repository identity, exact epochs, canonical content,
//! graph and history identities, policy, adapter, retention class, key
//! identity, integrity results, replica lag, fencing observations, authority
//! observations, clock observations, and enumerated copies explicitly. It
//! returns plans, decisions, and bounded measurements only.
//!
//! Clocks, hashing, stores, adapters, key material, fencing, role changes,
//! publication, and receipts remain in shells. No decision here proves that a
//! copy exists, that a writer stopped writing, or that a repository was
//! restored. Backup presence and replica freshness never authorize failover.

mod checks;
mod copies;
mod decision;
mod identities;
mod model;
mod plans;

pub use copies::{CopyFacts, CopyOperation, CopyOutcome, CopyRole, PropagationRequest};
pub use decision::{
    check_restore_request, decide_backup, decide_failover, decide_propagation, decide_replica,
    decide_restore,
};
pub use identities::{
    BackupIdentity, CopyIdentity, FencingIdentity, KeyIdentity, ReplicaIdentity, RestoreIdentity,
    WriterIdentity,
};
pub use model::{
    AuthorityFacts, BackupPolicy, CorruptionControl, EpochBinding, FailoverRequest,
    FencingObservation, IntegrityFacts, LagObservation, Manifest, PriorTransition, ReplicaFacts,
    ReplicaOperation, ReplicaRequest, RestoreRequest, RetentionClass, StagedRestore,
};
pub use plans::{
    measure, BackupDecision, BackupPlan, BackupRefusal, ClockWindow, CopyRef, EpochPosition,
    FailoverDecision, FailoverPlan, FailoverStop, Metrics, PointObservation, PropagationDecision,
    PropagationPlan, PropagationRefusal, ReplicaDecision, ReplicaView, RestoreDecision,
    RestoreObservation, RestorePlan, RestoreRefusal, StaleReason,
};

/// Deterministic rejection of structurally invalid recovery input.
///
/// These rejections are about malformed or unbounded input, not about policy.
/// Policy refusals are returned as a decision, never as an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A bounded input collection exceeded the reviewed policy.
    LimitExceeded(&'static str),
    /// The same identity appeared twice in one bounded collection.
    DuplicateEntry(&'static str),
    /// A reviewed policy identity or bound was zero or otherwise unusable.
    InvalidPolicy,
    /// An epoch binding names an absent all-zero identity, repeats an
    /// identity, or names its own parent.
    InvalidEpochBinding,
    /// An authority observation window ran backward.
    InvalidAuthorityWindow,
    /// The lost epoch position precedes the restored position.
    InvalidPointObservation,
    /// A clock window ended before it started, or its length overflowed.
    InvalidClockWindow,
    /// Supplied facts do not bind the reviewed policy identity.
    PolicyMismatch,
    /// A role-transition identity was reused for different request facts.
    TransitionIdentityConflict,
    /// A required identity, named by its field, was the all-zero absent
    /// sentinel.
    MissingIdentity(&'static str),
}
