//! Pure recovery plans, closed decision sets, and bounded measurements.
//!
//! No plan field proves that an effect occurred. A plan still requires
//! current authority, observed adapter outcomes, and a shell to execute it.
//! Measurements are bounded drill observations, never service guarantees.
mod elapsed;

pub use elapsed::{
    measure, ClockWindow, EpochPosition, Metrics, PointObservation, RestoreObservation,
};

/// Closed refusal set for one backup attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackupRefusal {
    /// No encryption-key identity, or only the all-zero absent one, was
    /// observed for the copy.
    MissingKeyIdentity,
    /// The adapter observed an incomplete or unverified copy.
    UnverifiedCopy,
    /// Integrity was observed without an adapter creation observation.
    MissingCreationObservation,
    /// The reviewed retention class is not permitted by policy.
    RetentionNotPermitted,
    /// The declared schedule had already expired at the creation instant.
    RetentionExpired,
}

/// Admitted backup binding. A copy with `is_observed` false was requested and
/// never observed, so it is never reported as a durable copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BackupPlan {
    /// Identity of this backup binding.
    pub backup_identity: super::identities::BackupIdentity,
    /// Identity of the source repository.
    pub repository_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact epoch and canonical identities the backup binds.
    pub binding: super::model::EpochBinding,
    /// Reviewed repository policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact backup adapter identity requested or observed.
    pub adapter_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed encryption-key identity.
    pub key_identity: super::identities::KeyIdentity,
    /// Reviewed retention class of the copy.
    pub retention: super::model::RetentionClass,
    /// Adapter creation observation, when one exists.
    pub created_at: Option<i64>,
    /// Adapter integrity results, when a completion was observed.
    pub integrity: Option<super::model::IntegrityFacts>,
    /// Whether a complete copy was observed.
    pub is_observed: bool,
}

/// Deterministic backup decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackupDecision {
    /// Policy refuses the backup.
    Refuse(BackupRefusal),
    /// The adapter request. No durable-copy claim is emitted.
    Plan(BackupPlan),
    /// The adapter observed a complete, verified copy.
    Observe(BackupPlan),
}

/// Closed refusal set for one restore admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestoreRefusal {
    /// The staged copy is not isolated from the active repository.
    StagingNotIsolated,
    /// The staged target is the active repository itself.
    TargetsActiveRepository,
    /// The staged canonical content identity differs from the backup binding.
    CanonicalIdentityMismatch,
    /// The staged graph differs from the bound graph, or an edge is missing.
    GraphClosureMismatch,
    /// The staged transaction history differs from the bound history.
    HistoryMismatch,
    /// The staged repository policy differs from the bound policy.
    PolicyIncompatible,
    /// The staged retention class is not admissible at the current time.
    RetentionInadmissible,
    /// A negative-corruption control did not detect every injected fault.
    CorruptionControlFailed,
    /// No current authority observation was supplied for publication.
    MissingAuthority,
    /// Current authority has expired.
    AuthorityExpired,
    /// Current authority does not permit restoring publication.
    AuthorityDenied,
    /// No current time was observed, so authority currency is undecidable.
    MissingClock,
}

/// Admitted restore plan. Publication remains a separate authorized effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestorePlan {
    /// Identity of this restore attempt.
    pub restore_identity: super::identities::RestoreIdentity,
    /// Exact backup binding that was restored.
    pub backup_identity: super::identities::BackupIdentity,
    /// Epoch restored into isolated staging.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed repository policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Bounded measurements derived from explicit observations.
    pub metrics: Metrics,
    /// Active-publication request, only when authority admitted it.
    pub publication: Option<neural_stream_memory_ir_store_core::store::PublicationRequest>,
}

/// Deterministic restore admission decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestoreDecision {
    /// Policy refuses the restore.
    Refuse(RestoreRefusal),
    /// Admitted into isolated staging with no publication plan.
    Stage(RestorePlan),
    /// Admitted with an authority-bound active-publication plan.
    Publish(RestorePlan),
}

/// Why one replica observation cannot serve the request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaleReason {
    /// The replica reported no lag observation.
    MissingLagObservation,
    /// The replica is not bound to the active epoch.
    NotAtActiveEpoch,
    /// Observed lag exceeds the reviewed policy bound.
    LagExceedsPolicy,
    /// The replica did not observe itself as read-only.
    NotReadOnly,
    /// No current time was observed, so the lag window is undecidable.
    MissingClock,
}

/// Observed replica facts carried into a decision and receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplicaView {
    /// Observed replica identity.
    pub replica_identity: super::identities::ReplicaIdentity,
    /// Writer the replica replicated from.
    pub source_writer: super::identities::WriterIdentity,
    /// Epoch the replica holds.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Observed lag in whole epochs, when the replica reported one.
    pub lag_epochs: Option<u64>,
    /// Always false: freshness never grants write authority.
    pub is_write_authorized: bool,
}

/// Deterministic replica decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplicaDecision {
    /// The replica serves reads at its bound epoch within the admitted lag.
    Serve(ReplicaView),
    /// A repository transaction was denied before any write.
    DenyWrite(ReplicaView),
    /// The replica observation is stale or incomplete.
    DenyStale(ReplicaView, StaleReason),
}

/// Why one role transition stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverStop {
    /// No authority observation was supplied.
    MissingAuthority,
    /// Current authority has expired or no current time was observed.
    AuthorityStale,
    /// Current authority does not permit a role transition.
    AuthorityDenied,
    /// No fencing result was observed for the prior writer: none was
    /// reported, it names the all-zero absent fencing identity, or it was
    /// observed after the decision instant.
    FencingUnknown,
    /// The adapter observed the prior writer still accepting writes.
    FencingFailed,
    /// The fencing result applies to a different writer.
    FencingWriterMismatch,
    /// The selected replica is not at the active epoch, is the prior writer
    /// itself, or bound no lag observation that the reviewed policy admits at
    /// the decision instant.
    ReplicaNotAdmitted,
    /// The replica did not observe itself as read-only.
    ReplicaNotReadOnly,
}

/// Admitted role transition plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FailoverPlan {
    /// Writer that was observed fenced.
    pub fenced_writer: super::identities::WriterIdentity,
    /// Observed fencing result binding.
    pub fencing_identity: super::identities::FencingIdentity,
    /// Replica that becomes the single writer.
    pub active_writer: super::identities::ReplicaIdentity,
    /// Epoch the new writer holds.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Current authority decision that admitted the transition.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Idempotent role-transition identity.
    pub idempotency_identity: neural_stream_memory_ir_store_core::store::IdempotencyIdentity,
}

/// Deterministic role-transition decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverDecision {
    /// Return the exact prior observed outcome without another effect.
    Replay(super::model::PriorTransition),
    /// Execute this role transition through current authority.
    Transition(FailoverPlan),
    /// No new writer becomes active.
    Stop(FailoverStop),
}

/// One enumerated copy named by a propagation plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CopyRef {
    /// Enumerated copy identity.
    pub copy_identity: super::identities::CopyIdentity,
    /// Copy role.
    pub role: super::copies::CopyRole,
}

/// One propagation plan over enumerated copies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PropagationPlan {
    /// Identity of the originating retained payload.
    pub payload_identity: super::identities::CopyIdentity,
    /// Requested operation.
    pub operation: super::copies::CopyOperation,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Copies with no observed successful outcome, in copy-identity order.
    pub pending: alloc::vec::Vec<CopyRef>,
    /// Copies that reported an observed successful outcome, in copy-identity
    /// order.
    pub resolved: alloc::vec::Vec<CopyRef>,
    /// Active hold that retained the payload, when one applies: the hold
    /// reported with the request, or for a purge without one, the least hold
    /// an enumerated copy declares or reports retaining it under.
    pub hold_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Whether the enumeration was observed complete, at least one copy was
    /// enumerated, and every in-scope copy reported an observed outcome.
    pub is_complete: bool,
}

/// Closed refusal set for one retention-propagation decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PropagationRefusal {
    /// No current time was observed, so retention admissibility is undecidable.
    MissingClock,
}

/// Deterministic retention-propagation decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PropagationDecision {
    /// Policy refuses the propagation.
    Refuse(PropagationRefusal),
    /// An active hold retains every copy without a destructive effect: the
    /// hold reported with the request, or a hold an enumerated copy declares
    /// or reports retaining it under.
    Withhold(alloc::boxed::Box<PropagationPlan>),
    /// The enumeration was observed complete, at least one copy was
    /// enumerated, and every in-scope copy reported an observed outcome.
    Complete(alloc::boxed::Box<PropagationPlan>),
    /// At least one in-scope copy has no observed outcome, or the enumeration
    /// was empty or not observed complete.
    Incomplete(alloc::boxed::Box<PropagationPlan>),
}
