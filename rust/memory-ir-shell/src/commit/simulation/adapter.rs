#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    None,
    BeforeCommit,
    ExpiredAuthority,
    PublicationFailed,
    PublicationUncertain,
}

pub(super) struct SimulatedHost {
    pub(super) state: neural_stream_memory_ir_store_core::store::RepositoryState,
    fault: Fault,
    pub(super) receipts: Vec<crate::commit::evidence::RepositoryReceipt>,
}

impl SimulatedHost {
    pub(super) fn new(fault: Fault) -> Result<Self, crate::commit::issue::ExecutionFailure> {
        Ok(Self {
            state: state()?,
            fault,
            receipts: Vec::new(),
        })
    }
}

impl crate::commit::ports::StatePort for SimulatedHost {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        crate::commit::issue::ExecutionFailure,
    > {
        let _active_observation = Vec::from([self.state.active_epoch.identity()]);
        Ok(self.state.clone())
    }
}

impl crate::commit::ports::AtomicCommitPort for SimulatedHost {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[crate::commit::CanonicalWrite],
    ) -> Result<crate::commit::ports::AtomicObservation, crate::commit::issue::ExecutionFailure>
    {
        if !canonical.is_empty() {
            return Err(crate::commit::issue::ExecutionFailure::CanonicalMismatch);
        }
        let mut phases =
            Vec::from([neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared]);
        if self.fault == Fault::BeforeCommit {
            phases
                .push(neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit);
        } else {
            phases.push(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed);
            let mut next = self.state.clone();
            next.artifacts.extend(plan.artifact_writes.clone());
            next.retained_epochs.push(plan.epoch);
            self.state = next;
        }
        Ok(crate::commit::ports::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases,
            adapter_identity: "simulated-atomic-adapter.v1".to_string(),
            canonical_content: Vec::new(),
            canonical_manifests: Vec::new(),
        })
    }
}

impl crate::commit::ports::AuthorityPort for SimulatedHost {
    fn current_authority(
        &mut self,
        _plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<crate::commit::ports::AuthorityObservation, crate::commit::issue::ExecutionFailure>
    {
        let _fault_observation = Vec::from([self.fault]);
        Ok(crate::commit::ports::AuthorityObservation {
            facts: authority(),
            binding_identity: "simulated-animus-binding.v1".to_string(),
            current_time: if self.fault == Fault::ExpiredAuthority {
                250
            } else {
                150
            },
        })
    }
}

impl crate::commit::ports::ActivePointerPort for SimulatedHost {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::ports::PointerObservation, crate::commit::issue::ExecutionFailure>
    {
        let _fault_observation = Vec::from([self.fault]);
        let mut phase = neural_stream_memory_ir_store_core::store::ObservedPhase::Published;
        let mut is_durable = true;
        if self.fault == Fault::PublicationFailed {
            phase = neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed;
            is_durable = false;
        } else if self.fault == Fault::PublicationUncertain {
            phase = neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain;
            is_durable = false;
        }
        if is_durable
            && let Some(epoch) = self
                .state
                .retained_epochs
                .iter()
                .find(|epoch| epoch.identity() == request.epoch)
        {
            self.state.active_epoch = *epoch;
        }
        Ok(crate::commit::ports::PointerObservation {
            epoch: request.epoch,
            phase,
            adapter_identity: crate::commit::pointer::ADAPTER_ID.to_string(),
            durability_observed: is_durable,
        })
    }
}

impl crate::commit::ports::ReceiptPort for SimulatedHost {
    fn record_receipt(
        &mut self,
        receipt: &crate::commit::evidence::RepositoryReceipt,
    ) -> Result<(), crate::commit::issue::ExecutionFailure> {
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

pub(super) const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(super) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(content(byte))
}

fn artifact(
    name: &str,
    byte: u8,
    is_evidence: bool,
) -> Result<
    neural_stream_memory_ir_store_core::store::ArtifactRecord,
    crate::commit::issue::ExecutionFailure,
> {
    Ok(neural_stream_memory_ir_store_core::store::ArtifactRecord {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| crate::commit::issue::ExecutionFailure::FixtureInput)?,
        content_identity: content(byte),
        is_evidence,
    })
}

fn state() -> Result<
    neural_stream_memory_ir_store_core::store::RepositoryState,
    crate::commit::issue::ExecutionFailure,
> {
    Ok(neural_stream_memory_ir_store_core::store::RepositoryState {
        active_epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
            epoch(2),
            Some(epoch(1)),
            content(3),
            content(4),
            content(5),
        ),
        retained_epochs: vec![neural_stream_memory_ir_store_core::store::Epoch::bind(
            epoch(1),
            None,
            content(6),
            content(7),
            content(8),
        )],
        artifacts: vec![artifact("source", 10, true)?],
        prior_outcomes: Vec::new(),
    })
}

pub(super) const fn authority() -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: content(40),
        can_commit: true,
        can_publish: true,
        can_rollback: true,
        observed_at: 100,
        valid_until: 200,
    }
}

pub(super) const fn policy() -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
    neural_stream_memory_ir_store_core::store::RepositoryPolicy {
        policy_identity: content(41),
        max_artifact_writes: 8,
        max_edge_changes: 8,
        max_status_changes: 8,
        max_events: 8,
        max_retained_epochs: 8,
        max_artifacts: 32,
        max_prior_outcomes: 8,
    }
}

pub(super) fn request() -> Result<
    neural_stream_memory_ir_store_core::store::TransactionRequest,
    crate::commit::issue::ExecutionFailure,
> {
    Ok(
        neural_stream_memory_ir_store_core::store::TransactionRequest {
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    content(20),
                ),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    content(21),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(content(
                    22,
                )),
            expected_parent: epoch(2),
            new_epoch_identity: epoch(23),
            next_artifact_set_identity: content(24),
            next_graph_identity: content(25),
            next_status_set_identity: content(26),
            artifact_writes: vec![artifact("new", 30, false)?],
            edge_changes: Vec::new(),
            status_changes: Vec::new(),
            events: vec![neural_stream_memory_ir_store_core::store::EventChange {
                event_identity: content(31),
                kind: neural_stream_memory_ir_store_core::store::EventKind::CommitPlanned,
            }],
            mode: neural_stream_memory_ir_store_core::store::TransactionMode::Commit,
            authority: authority(),
            current_time: Some(150),
        },
    )
}
