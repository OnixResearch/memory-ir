pub(crate) const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(crate) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(content(byte))
}

pub(crate) fn artifact(
    name: &str,
    byte: u8,
    is_evidence: bool,
) -> Result<neural_stream_memory_ir_store_core::store::ArtifactRecord, &'static str> {
    Ok(neural_stream_memory_ir_store_core::store::ArtifactRecord {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| "artifact identity must validate")?,
        content_identity: content(byte),
        is_evidence,
    })
}

pub(crate) fn state()
-> Result<neural_stream_memory_ir_store_core::store::RepositoryState, &'static str> {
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

pub(crate) const fn authority() -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: content(40),
        can_commit: true,
        can_publish: true,
        can_rollback: true,
        observed_at: 100,
        valid_until: 200,
    }
}

pub(crate) const fn policy() -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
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

pub(crate) fn request()
-> Result<neural_stream_memory_ir_store_core::store::TransactionRequest, &'static str> {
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
            edge_changes: vec![neural_stream_memory_ir_store_core::store::EdgeChange {
                source: neural_stream_memory_ir_contracts_core::ArtifactId::parse("source")
                    .map_err(|_error| "source identity must validate")?,
                target: neural_stream_memory_ir_contracts_core::ArtifactId::parse("new")
                    .map_err(|_error| "target identity must validate")?,
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Add,
            }],
            status_changes: vec![neural_stream_memory_ir_store_core::store::StatusChange {
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("new")
                    .map_err(|_error| "status identity must validate")?,
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            }],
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

pub struct FakeHost {
    pub state: neural_stream_memory_ir_store_core::store::RepositoryState,
    pub atomic_phases: Vec<neural_stream_memory_ir_store_core::store::ObservedPhase>,
    pub authority: neural_stream_memory_ir_shell::commit::AuthorityObservation,
    pub pointer_phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
    pub pointer_durable: bool,
    pub pointer_epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    /// Fail the pointer port without an observation and without moving it.
    pub pointer_fails: bool,
    pub receipt_fails: bool,
    pub authority_fails: bool,
    /// Keep each commit's prior outcome in the state, as a durable host
    /// that remembers transactions for exact replay does.
    pub retain_outcomes: bool,
    pub calls: Vec<&'static str>,
    pub receipts: Vec<neural_stream_memory_ir_shell::commit::RepositoryReceipt>,
}

impl FakeHost {
    pub(crate) fn healthy() -> Result<Self, &'static str> {
        Ok(Self {
            state: state()?,
            atomic_phases: vec![
                neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
                neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
            ],
            authority: neural_stream_memory_ir_shell::commit::AuthorityObservation {
                facts: authority(),
                binding_identity: "animus-authority-binding".to_string(),
                current_time: 150,
            },
            pointer_phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            pointer_durable: true,
            pointer_epoch: None,
            pointer_fails: false,
            receipt_fails: false,
            authority_fails: false,
            retain_outcomes: false,
            calls: Vec::new(),
            receipts: Vec::new(),
        })
    }
}

impl neural_stream_memory_ir_shell::commit::StatePort for FakeHost {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("load");
        self.calls = calls;
        Ok(self.state.clone())
    }
}

impl neural_stream_memory_ir_shell::commit::AtomicCommitPort for FakeHost {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[neural_stream_memory_ir_shell::commit::CanonicalWrite],
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AtomicObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        if !canonical.is_empty() {
            return Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::CanonicalMismatch);
        }
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("atomic");
        self.calls = calls;
        if self
            .atomic_phases
            .contains(&neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
        {
            let mut next = self.state.clone();
            next.artifacts.extend(plan.artifact_writes.clone());
            next.retained_epochs.push(plan.epoch);
            if self.retain_outcomes {
                next.prior_outcomes
                    .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
                        transaction_identity: plan.transaction_identity,
                        idempotency_identity: plan.idempotency_identity,
                        request_identity: plan.request_identity,
                        expected_parent: plan.epoch.parent().ok_or(
                            neural_stream_memory_ir_shell::commit::ExecutionFailure::FixtureInput,
                        )?,
                        transition_epoch: plan.epoch.identity(),
                        publication_epoch: plan.publication.epoch,
                        phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
                    });
            }
            self.state = next;
        }
        Ok(neural_stream_memory_ir_shell::commit::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases: self.atomic_phases.clone(),
            adapter_identity: "controlled-atomic-adapter.v1".to_string(),
            canonical_content: Vec::new(),
            canonical_manifests: Vec::new(),
        })
    }
}

impl neural_stream_memory_ir_shell::commit::AuthorityPort for FakeHost {
    fn current_authority(
        &mut self,
        _plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AuthorityObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("authority");
        self.calls = calls;
        if self.authority_fails {
            return Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AuthorityAdapter);
        }
        Ok(self.authority.clone())
    }
}

impl neural_stream_memory_ir_shell::commit::ActivePointerPort for FakeHost {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::PointerObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("publish");
        self.calls = calls;
        if self.pointer_fails {
            return Err(
                neural_stream_memory_ir_shell::commit::ExecutionFailure::PublicationAdapter,
            );
        }
        let is_moved = self.pointer_phase
            == neural_stream_memory_ir_store_core::store::ObservedPhase::Published
            && self.pointer_durable;
        if is_moved
            && let Some(epoch) = self
                .state
                .retained_epochs
                .iter()
                .find(|value| value.identity() == request.epoch)
        {
            let previous = self.state.active_epoch;
            self.state.active_epoch = *epoch;
            if self.retain_outcomes {
                // Keep the state a valid replay input: the published epoch
                // leaves the retained set and the replaced one joins it.
                self.state
                    .retained_epochs
                    .retain(|value| value.identity() != request.epoch);
                self.state.retained_epochs.push(previous);
            }
        }
        if self.retain_outcomes {
            for outcome in &mut self.state.prior_outcomes {
                if outcome.publication_epoch == request.epoch {
                    // An undurable Published observation leaves the commit
                    // unpublished; failed and uncertain phases stay as seen.
                    outcome.phase = if is_moved {
                        neural_stream_memory_ir_store_core::store::ObservedPhase::Published
                    } else if self.pointer_phase
                        == neural_stream_memory_ir_store_core::store::ObservedPhase::Published
                    {
                        neural_stream_memory_ir_store_core::store::ObservedPhase::Committed
                    } else {
                        self.pointer_phase
                    };
                }
            }
        }
        Ok(neural_stream_memory_ir_shell::commit::PointerObservation {
            epoch: self.pointer_epoch.unwrap_or(request.epoch),
            phase: self.pointer_phase,
            adapter_identity: "controlled-pointer-adapter.v1".to_string(),
            durability_observed: self.pointer_durable,
        })
    }
}

impl neural_stream_memory_ir_shell::commit::ReceiptPort for FakeHost {
    fn record_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::commit::RepositoryReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::commit::ExecutionFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("receipt");
        self.calls = calls;
        if self.receipt_fails {
            return Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::ReceiptAdapter);
        }
        self.receipts.push(receipt.clone());
        Ok(())
    }
}
