/// Graph-edge mutation included in one atomic transaction.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EdgeMutation {
    /// Add an admitted dependency edge.
    Add,
    /// Remove an edge from the active graph without deleting retained evidence.
    Remove,
}

/// One atomic graph-edge change.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EdgeChange {
    /// Source artifact.
    pub source: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Target artifact.
    pub target: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Relationship kind.
    pub relation: neural_stream_memory_ir_planner_core::RelationKind,
    /// Requested mutation.
    pub mutation: EdgeMutation,
}

/// One atomic publication-status change.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct StatusChange {
    /// Artifact whose status changes.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// New lifecycle status.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
}

/// One immutable event appended by an atomic transaction.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EventChange {
    /// Caller-verified event content identity.
    pub event_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable domain event kind.
    pub kind: EventKind,
}

/// Closed repository event categories.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EventKind {
    /// A normal epoch transition was planned.
    CommitPlanned,
    /// A rollback transition was planned.
    RollbackPlanned,
}

/// Requested transition kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransactionMode {
    /// Create and publish the new transition epoch.
    Commit,
    /// Create an audit transition and republish one retained epoch.
    Rollback {
        /// Retained verified epoch selected by current authority.
        target: super::identities::EpochIdentity,
    },
}

/// Explicit authority observations supplied by the shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Content identity of the external authority decision. The all-zero
    /// digest means no decision was observed and authorizes nothing.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether durable commit is currently authorized.
    pub can_commit: bool,
    /// Whether active-pointer publication is currently authorized.
    pub can_publish: bool,
    /// Whether rollback is currently authorized.
    pub can_rollback: bool,
    /// Time at which the external decision was observed.
    pub observed_at: i64,
    /// Exclusive expiry of the external decision.
    pub valid_until: i64,
}

/// Explicit bounded repository policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RepositoryPolicy {
    /// Content identity of the reviewed policy. The all-zero digest means no
    /// reviewed policy exists and is rejected.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum artifact writes in one transaction.
    pub max_artifact_writes: u16,
    /// Maximum graph changes in one transaction.
    pub max_edge_changes: u16,
    /// Maximum status changes in one transaction.
    pub max_status_changes: u16,
    /// Maximum events in one transaction.
    pub max_events: u16,
    /// Maximum retained epochs accepted as current state facts.
    pub max_retained_epochs: u16,
    /// Maximum artifact records accepted as current state facts.
    pub max_artifacts: u16,
    /// Maximum prior transaction outcomes accepted as current state facts.
    pub max_prior_outcomes: u16,
}

impl RepositoryPolicy {
    pub(crate) fn validate(self) -> Result<(), super::issue::TransitionError> {
        // The all-zero digest is the repository-wide "no reviewed policy"
        // sentinel; every plan records this identity as the policy that
        // admitted its effects.
        if self.policy_identity.digest_bytes() == [0; 32] {
            return Err(super::issue::TransitionError::InvalidRepositoryPolicy);
        }
        let bounds = [
            self.max_artifact_writes,
            self.max_edge_changes,
            self.max_status_changes,
            self.max_events,
            self.max_retained_epochs,
            self.max_artifacts,
            self.max_prior_outcomes,
        ];
        if bounds.contains(&0) {
            return Err(super::issue::TransitionError::InvalidRepositoryPolicy);
        }
        Ok(())
    }
}

/// Complete explicit input for one repository transition decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransactionRequest {
    /// Transaction identity.
    pub transaction_identity: super::identities::TransactionIdentity,
    /// Exact retry-coalescing identity.
    pub idempotency_identity: super::identities::IdempotencyIdentity,
    /// Content identity of the complete request.
    pub request_identity: super::identities::RequestIdentity,
    /// Active epoch expected by the caller.
    pub expected_parent: super::identities::EpochIdentity,
    /// Identity of the new immutable transition epoch.
    pub new_epoch_identity: super::identities::EpochIdentity,
    /// Complete next artifact-set identity.
    pub next_artifact_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete next graph identity.
    pub next_graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete next status-set identity.
    pub next_status_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Atomic immutable artifact writes.
    pub artifact_writes: alloc::vec::Vec<super::snapshot::ArtifactRecord>,
    /// Atomic graph-edge changes.
    pub edge_changes: alloc::vec::Vec<EdgeChange>,
    /// Atomic status changes.
    pub status_changes: alloc::vec::Vec<StatusChange>,
    /// Atomic event appends.
    pub events: alloc::vec::Vec<EventChange>,
    /// Commit or rollback transition.
    pub mode: TransactionMode,
    /// Current authority facts observed by the shell.
    pub authority: AuthorityFacts,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}

/// Active-pointer publication request emitted only after policy admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PublicationRequest {
    /// Epoch to make active after durable commit.
    pub epoch: super::identities::EpochIdentity,
    /// Authority decision that must be rechecked before publication.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Pure all-or-nothing effect plan. No field proves execution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransactionPlan {
    /// Complete new transition epoch.
    pub epoch: super::snapshot::Epoch,
    /// Atomic artifact writes.
    pub artifact_writes: alloc::vec::Vec<super::snapshot::ArtifactRecord>,
    /// Atomic graph changes.
    pub edge_changes: alloc::vec::Vec<EdgeChange>,
    /// Atomic status changes.
    pub status_changes: alloc::vec::Vec<StatusChange>,
    /// Atomic events.
    pub events: alloc::vec::Vec<EventChange>,
    /// Publication requested only after durable commit.
    pub publication: PublicationRequest,
    /// Transaction identity.
    pub transaction_identity: super::identities::TransactionIdentity,
    /// Idempotency identity.
    pub idempotency_identity: super::identities::IdempotencyIdentity,
    /// Request identity.
    pub request_identity: super::identities::RequestIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority decision identity.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether this plan is a rollback transition.
    pub is_rollback: bool,
}

/// Deterministic repository decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransactionDecision {
    /// Execute this candidate plan through an authorized shell.
    Plan(alloc::boxed::Box<TransactionPlan>),
    /// Return the exact prior observed outcome without another effect.
    Replay(super::snapshot::PriorOutcome),
}
