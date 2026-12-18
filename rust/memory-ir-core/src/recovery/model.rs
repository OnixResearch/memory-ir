//! Explicit recovery facts supplied to the pure policy.
//!
//! Every field is a caller observation or a reviewed policy bound. No field
//! proves that a copy exists, that a writer was fenced, that a key was
//! available, or that a restore was published. The core reads no clock, opens
//! no store, and holds no secret key material.

/// Complete epoch binding of one backup or replica copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpochBinding {
    /// Exact complete epoch identity.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact parent epoch, when one was observed.
    pub parent: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    /// Canonical artifact-set identity of that epoch.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Canonical graph identity of that epoch.
    pub graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of the retained transaction history of that epoch.
    pub history_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Reviewed retention class of one copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetentionClass {
    /// The copy expires at an exclusive reviewed instant.
    Scheduled {
        /// Exclusive expiry instant.
        expires_at: i64,
    },
    /// An active hold keeps the copy regardless of any schedule.
    Held {
        /// Hold identity reported by the imposing authority.
        hold_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// Reviewed policy retains the copy without a scheduled expiry.
    Indefinite,
}

/// Observed integrity results for one backup adapter completion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntegrityFacts {
    /// Whether the adapter re-verified the canonical content identity.
    pub is_content_verified: bool,
    /// Whether the adapter re-verified the complete graph identity.
    pub is_graph_verified: bool,
    /// Whether the adapter re-verified the transaction history.
    pub is_history_verified: bool,
    /// Whether the adapter observed every declared artifact byte.
    pub has_complete_bytes: bool,
    /// Observed artifact count in the copy.
    pub artifact_count: u64,
    /// Observed graph-edge count in the copy.
    pub edge_count: u64,
}

impl IntegrityFacts {
    /// Return whether every declared integrity verification was observed.
    #[must_use]
    pub const fn is_verified(&self) -> bool {
        self.is_content_verified
            && self.is_graph_verified
            && self.is_history_verified
            && self.has_complete_bytes
    }

    /// Return whether the copy contains at least one observed artifact.
    #[must_use]
    pub const fn is_non_empty(&self) -> bool {
        self.artifact_count > 0
    }
}

/// Unobserved and observed facts of one backup attempt.
///
/// The shell supplies only what an adapter observed. A scheduled backup has no
/// creation observation and no integrity result, so this request describes a
/// requested copy, never a durable one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    /// Identity of this backup binding.
    pub backup_identity: super::identities::BackupIdentity,
    /// Identity of the source repository.
    pub repository_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact epoch and canonical identities the backup binds.
    pub binding: EpochBinding,
    /// Reviewed repository policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact backup adapter identity.
    pub adapter_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed encryption-key identity, when the key was available.
    pub key_identity: Option<super::identities::KeyIdentity>,
    /// Reviewed retention class of the copy.
    pub retention: RetentionClass,
    /// Adapter creation observation, when one exists.
    pub created_at: Option<i64>,
    /// Adapter integrity results, when a completion was observed.
    pub integrity: Option<IntegrityFacts>,
}

/// Reviewed bounds for backup creation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BackupPolicy {
    /// Content identity of the reviewed policy.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the reviewed policy export permits a keyless copy.
    ///
    /// A planned copy always binds an observed key identity, so a copy with no
    /// key identity is refused even when this permits one.
    pub allows_plaintext: bool,
    /// Whether reviewed policy permits retention without a schedule.
    pub permits_indefinite_retention: bool,
    /// Maximum enumerated copies in one retention decision.
    pub max_copies: u16,
    /// Maximum admitted replica lag in epochs.
    pub max_lag_epochs: u64,
}

/// One observed replica lag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LagObservation {
    /// Observed lag in whole epochs behind the active epoch.
    pub epochs_behind: u64,
    /// Instant at which the lag was observed.
    pub observed_at: i64,
}

/// Observed facts of one read-only replica.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplicaFacts {
    /// Observed replica identity.
    pub replica_identity: super::identities::ReplicaIdentity,
    /// Exact epoch and canonical identities the replica holds.
    pub binding: EpochBinding,
    /// Writer the replica replicated from.
    pub source_writer: super::identities::WriterIdentity,
    /// Observed lag, when the replica reported one.
    pub lag: Option<LagObservation>,
    /// Whether the replica observed itself as read-only.
    pub is_read_only: bool,
}

/// Observed replica operation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplicaOperation {
    /// Serve an epoch-bound read.
    Read,
    /// Attempt a repository transaction.
    Transaction,
}

/// One replica decision request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplicaRequest {
    /// Observed replica facts.
    pub replica: ReplicaFacts,
    /// Epoch the active repository reports.
    pub active_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Requested operation.
    pub operation: ReplicaOperation,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}

/// Current authority observations for one role change or publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Identity of the current external authority decision.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the exact role transition is currently authorized.
    pub can_transition_role: bool,
    /// Whether publishing the restored epoch is currently authorized.
    pub can_publish_restore: bool,
    /// Time at which the external decision was observed.
    pub observed_at: i64,
    /// Exclusive expiry of the external decision.
    pub valid_until: i64,
}

/// One observed prior-writer fencing result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FencingObservation {
    /// Exact observed fencing result identity.
    pub fencing_identity: super::identities::FencingIdentity,
    /// Writer the fencing result applies to.
    pub writer: super::identities::WriterIdentity,
    /// Whether the adapter observed the writer stop accepting writes.
    pub is_fenced: bool,
    /// Instant at which the fencing was observed.
    pub observed_at: i64,
}

/// One prior observed role transition retained for exact replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PriorTransition {
    /// Idempotency identity of the prior transition.
    pub idempotency_identity: neural_stream_memory_ir_store_core::store::IdempotencyIdentity,
    /// Content identity of the prior transition request.
    pub request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Writer that became active in the prior transition.
    pub active_writer: super::identities::WriterIdentity,
}

/// Complete explicit request for one role transition decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FailoverRequest {
    /// Writer that must be fenced before another writer becomes active.
    pub prior_writer: super::identities::WriterIdentity,
    /// Replica selected for promotion.
    pub replica: ReplicaFacts,
    /// Epoch the active repository reports.
    pub active_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Idempotency identity of this role transition.
    pub idempotency_identity: neural_stream_memory_ir_store_core::store::IdempotencyIdentity,
    /// Content identity of the complete transition request.
    pub request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed fencing result, when the adapter reported one.
    pub fencing: Option<FencingObservation>,
    /// Current external authority observation, when one was obtained.
    pub authority: Option<AuthorityFacts>,
    /// Prior observed transition retained for replay, when one exists.
    pub prior: Option<PriorTransition>,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}

/// Observed negative-corruption control results for one staged restore.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorruptionControl {
    /// Number of corruptions injected into the staged copy.
    pub injected: u64,
    /// Number of injected corruptions the control detected.
    pub detected: u64,
    /// Number of graph edges missing from the staged copy.
    pub missing_edges: u64,
}

impl CorruptionControl {
    /// Return whether every injected corruption was detected.
    ///
    /// A control that injected nothing detected nothing, so it proves nothing
    /// and does not count as detected; `injected` must be positive.
    #[must_use]
    pub const fn is_detected(&self) -> bool {
        self.injected > 0 && self.injected == self.detected
    }
}

/// Observed facts of one isolated staged restore.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StagedRestore {
    /// Content identity observed in the staged copy.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Graph identity observed in the staged copy.
    pub graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Transaction-history identity observed in the staged copy.
    pub history_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Repository policy identity observed in the staged copy.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the staged copy is isolated from the active repository.
    pub is_isolated: bool,
    /// Whether the staged target is the active repository itself.
    pub targets_active_repository: bool,
    /// Retention class observed in the staged copy.
    pub retention: RetentionClass,
    /// Observed negative-corruption control results.
    pub corruption: CorruptionControl,
}

/// Complete explicit request for one restore admission decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestoreRequest {
    /// Identity of this restore attempt.
    pub restore_identity: super::identities::RestoreIdentity,
    /// Exact backup binding being restored.
    pub backup_identity: super::identities::BackupIdentity,
    /// Epoch binding the backup declares.
    pub binding: EpochBinding,
    /// Reviewed repository policy identity bound by the backup.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed facts of the isolated staged copy.
    pub staged: StagedRestore,
    /// Current external authority observation, when one was obtained.
    pub authority: Option<AuthorityFacts>,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}
