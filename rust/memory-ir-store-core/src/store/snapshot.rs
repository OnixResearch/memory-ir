/// Immutable artifact identity and the canonical bytes it binds.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ArtifactRecord {
    /// Stable logical artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Shell-verified canonical byte identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether this record is immutable evidence.
    pub is_evidence: bool,
}

/// Immutable snapshot identity for one complete repository graph state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Epoch {
    identity: super::identities::EpochIdentity,
    parent: Option<super::identities::EpochIdentity>,
    artifact_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    status_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl Epoch {
    /// Construct an epoch from shell-verified complete-state identities.
    #[must_use]
    pub const fn bind(
        identity: super::identities::EpochIdentity,
        parent: Option<super::identities::EpochIdentity>,
        artifact_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        status_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self {
            identity,
            parent,
            artifact_set_identity,
            graph_identity,
            status_set_identity,
        }
    }

    /// Return the complete epoch identity.
    #[must_use]
    pub const fn identity(&self) -> super::identities::EpochIdentity {
        self.identity
    }

    /// Return the exact parent epoch.
    #[must_use]
    pub const fn parent(&self) -> Option<super::identities::EpochIdentity> {
        self.parent
    }

    /// Return the complete artifact-set identity.
    #[must_use]
    pub const fn artifact_set_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.artifact_set_identity
    }

    /// Return the complete graph identity.
    #[must_use]
    pub const fn graph_identity(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.graph_identity
    }

    /// Return the complete status-set identity.
    #[must_use]
    pub const fn status_set_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.status_set_identity
    }

    /// Whether this epoch names the absent all-zero digest as its identity, a
    /// declared parent, or one of its complete-set identities.
    fn names_absent_identity(&self) -> bool {
        let is_parent_absent = self
            .parent
            .is_some_and(|parent| parent.content_identity().digest_bytes() == [0; 32]);
        let identities = [
            self.identity.content_identity(),
            self.artifact_set_identity,
            self.graph_identity,
            self.status_set_identity,
        ];
        is_parent_absent
            || identities
                .iter()
                .any(|identity| identity.digest_bytes() == [0; 32])
    }
}

/// Last shell-observed phase for one transaction.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ObservedPhase {
    /// A transaction plan was durably prepared but not committed.
    Prepared,
    /// All declared repository state was durably committed.
    Committed,
    /// The active pointer publication was observed.
    Published,
    /// The caller acknowledgement was observed.
    Acknowledged,
    /// Failure was observed before durable commit.
    FailedBeforeCommit,
    /// Failure was observed before active-pointer publication committed.
    PublicationFailed,
    /// Active-pointer visibility may have committed, but durability is uncertain.
    PublicationUncertain,
}

/// Prior observed outcome retained for exact replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PriorOutcome {
    /// Transaction identity.
    pub transaction_identity: super::identities::TransactionIdentity,
    /// Idempotency identity.
    pub idempotency_identity: super::identities::IdempotencyIdentity,
    /// Complete request content identity.
    pub request_identity: super::identities::RequestIdentity,
    /// Parent active when the request was admitted.
    pub expected_parent: super::identities::EpochIdentity,
    /// Epoch created by the durable transition.
    pub transition_epoch: super::identities::EpochIdentity,
    /// Epoch requested for active-pointer publication.
    pub publication_epoch: super::identities::EpochIdentity,
    /// Last observed phase.
    pub phase: ObservedPhase,
}

impl PriorOutcome {
    /// Whether this outcome names the absent all-zero digest as any identity.
    fn names_absent_identity(&self) -> bool {
        let identities = [
            self.transaction_identity.content_identity(),
            self.idempotency_identity.content_identity(),
            self.request_identity.content_identity(),
            self.expected_parent.content_identity(),
            self.transition_epoch.content_identity(),
            self.publication_epoch.content_identity(),
        ];
        identities
            .iter()
            .any(|identity| identity.digest_bytes() == [0; 32])
    }
}

/// Explicit in-memory facts supplied to repository policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryState {
    /// Current active epoch.
    pub active_epoch: Epoch,
    /// Retained immutable epochs, including rollback candidates.
    pub retained_epochs: alloc::vec::Vec<Epoch>,
    /// Current immutable artifact records.
    pub artifacts: alloc::vec::Vec<ArtifactRecord>,
    /// Prior observed transaction outcomes.
    pub prior_outcomes: alloc::vec::Vec<PriorOutcome>,
}

impl RepositoryState {
    pub(crate) fn validate(
        &self,
        policy: super::transition::RepositoryPolicy,
    ) -> Result<(), super::issue::TransitionError> {
        let is_over_limit = self.retained_epochs.len() > usize::from(policy.max_retained_epochs)
            || self.artifacts.len() > usize::from(policy.max_artifacts)
            || self.prior_outcomes.len() > usize::from(policy.max_prior_outcomes);
        if is_over_limit {
            return Err(super::issue::TransitionError::InvalidRepositoryState);
        }
        // The all-zero digest is the absent identity: no supplied epoch, prior
        // outcome, or artifact record may name it, so neither a replay nor a
        // plan can carry it out of the state.
        if self.names_absent_identity() {
            return Err(super::issue::TransitionError::MissingIdentity);
        }
        let mut epochs = alloc::collections::BTreeSet::new();
        epochs.insert(self.active_epoch.identity());
        let is_epoch_set_unique = self
            .retained_epochs
            .iter()
            .all(|epoch| epochs.insert(epoch.identity()));
        let is_artifact_set_unique = self.unique_artifacts();
        let is_outcome_set_unique = self.unique_outcomes();
        if !is_epoch_set_unique || !is_artifact_set_unique || !is_outcome_set_unique {
            return Err(super::issue::TransitionError::InvalidRepositoryState);
        }
        debug_assert!(epochs.len() > self.retained_epochs.len());
        debug_assert!(self.artifacts.len() <= usize::from(policy.max_artifacts));
        Ok(())
    }

    fn names_absent_identity(&self) -> bool {
        self.active_epoch.names_absent_identity()
            || self
                .retained_epochs
                .iter()
                .any(Epoch::names_absent_identity)
            || self
                .prior_outcomes
                .iter()
                .any(PriorOutcome::names_absent_identity)
            || self
                .artifacts
                .iter()
                .any(|artifact| artifact.content_identity.digest_bytes() == [0; 32])
    }

    fn unique_artifacts(&self) -> bool {
        let mut artifacts = alloc::collections::BTreeSet::new();
        self.artifacts
            .iter()
            .all(|artifact| artifacts.insert(artifact.artifact_id.clone()))
    }

    fn unique_outcomes(&self) -> bool {
        let mut transactions = alloc::collections::BTreeSet::new();
        let mut idempotency = alloc::collections::BTreeSet::new();
        self.prior_outcomes.iter().all(|outcome| {
            transactions.insert(outcome.transaction_identity)
                && idempotency.insert(outcome.idempotency_identity)
        })
    }
}
