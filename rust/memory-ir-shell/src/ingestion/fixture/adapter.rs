pub(super) struct CampaignHost {
    pub(super) state: neural_stream_memory_ir_store_core::store::RepositoryState,
    pub(super) atomic_calls: u32,
    pub(super) quarantine_calls: u32,
    pub(super) redaction_calls: u32,
    pub(super) admission_receipts: Vec<super::super::evidence::AdmissionReceipt>,
}

impl CampaignHost {
    pub(super) fn new() -> Result<Self, super::super::issue::OperationFailure> {
        let artifact_id =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse("campaign-source")
                .map_err(|_error| super::super::issue::OperationFailure::Fixture)?;
        Ok(Self {
            state: neural_stream_memory_ir_store_core::store::RepositoryState {
                active_epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
                    super::sample::epoch(2),
                    Some(super::sample::epoch(1)),
                    super::sample::identity(30),
                    super::sample::identity(31),
                    super::sample::identity(32),
                ),
                retained_epochs: vec![neural_stream_memory_ir_store_core::store::Epoch::bind(
                    super::sample::epoch(1),
                    None,
                    super::sample::identity(33),
                    super::sample::identity(34),
                    super::sample::identity(35),
                )],
                artifacts: vec![neural_stream_memory_ir_store_core::store::ArtifactRecord {
                    artifact_id,
                    content_identity: super::sample::identity(36),
                    is_evidence: true,
                }],
                prior_outcomes: Vec::new(),
            },
            atomic_calls: 0,
            quarantine_calls: 0,
            redaction_calls: 0,
            admission_receipts: Vec::new(),
        })
    }
}

impl crate::commit::StatePort for CampaignHost {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        crate::commit::ExecutionFailure,
    > {
        Ok(self.state.clone())
    }
}

impl crate::commit::AtomicCommitPort for CampaignHost {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[crate::commit::CanonicalWrite],
    ) -> Result<crate::commit::AtomicObservation, crate::commit::ExecutionFailure> {
        if !canonical.is_empty() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        self.atomic_calls = self.atomic_calls.saturating_add(1);
        self.state.artifacts.extend(plan.artifact_writes.clone());
        self.state.retained_epochs.push(plan.epoch);
        Ok(crate::commit::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases: vec![
                neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
                neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
            ],
            adapter_identity: "campaign-atomic.v1".to_string(),
            canonical_content: Vec::new(),
            canonical_manifests: Vec::new(),
        })
    }
}

impl crate::commit::AuthorityPort for CampaignHost {
    fn current_authority(
        &mut self,
        _plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<crate::commit::AuthorityObservation, crate::commit::ExecutionFailure> {
        Ok(crate::commit::AuthorityObservation {
            facts: super::sample::repository_authority(),
            binding_identity: "campaign-animus-authority.v1".to_string(),
            current_time: 110,
        })
    }
}

impl crate::commit::ActivePointerPort for CampaignHost {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        let _publication_observation = Vec::from([request.epoch]);
        if let Some(epoch) = self
            .state
            .retained_epochs
            .iter()
            .find(|epoch| epoch.identity() == request.epoch)
        {
            self.state.active_epoch = *epoch;
        }
        Ok(crate::commit::PointerObservation {
            epoch: request.epoch,
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            adapter_identity: crate::commit::ADAPTER_ID.to_string(),
            durability_observed: true,
        })
    }
}

impl crate::commit::ReceiptPort for CampaignHost {
    fn record_receipt(
        &mut self,
        _receipt: &crate::commit::RepositoryReceipt,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        Ok(())
    }
}

impl super::super::ports::QuarantinePort for CampaignHost {
    fn quarantine(
        &mut self,
        plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<super::super::ports::QuarantineObservation, super::super::issue::OperationFailure>
    {
        self.quarantine_calls = self.quarantine_calls.saturating_add(1);
        Ok(super::super::ports::QuarantineObservation {
            admission_identity: plan.admission_identity,
            content_identity: plan.content_identity,
            quarantine_identity: super::sample::identity(80),
            adapter_identity: "campaign-quarantine.v1".to_string(),
            stored: true,
            retrieval_exposed: false,
        })
    }
}

impl super::super::ports::RedactionPort for CampaignHost {
    fn redact(
        &mut self,
        command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        _quarantine: &super::super::ports::QuarantineObservation,
    ) -> Result<super::super::ports::RedactionObservation, super::super::issue::OperationFailure>
    {
        self.redaction_calls = self.redaction_calls.saturating_add(1);
        Ok(super::super::ports::RedactionObservation {
            source_content_identity: command.content_identity,
            redacted_content_identity: super::sample::identity(82),
            redacted_admission_identity: super::sample::identity(81),
            redacted_idempotency_identity: super::sample::identity(83),
            redaction_identity: super::sample::identity(84),
            redacted_payload: super::sample::payload("[credential redacted]")?,
            adapter_identity: super::super::ports::VALENCE_REDACTION_ADAPTER.to_string(),
            information_loss: true,
            raw_retrieval_exposed: false,
        })
    }
}

impl super::super::ports::AdmissionReceiptPort for CampaignHost {
    fn record_admission_receipt(
        &mut self,
        receipt: &super::super::evidence::AdmissionReceipt,
    ) -> Result<(), super::super::issue::OperationFailure> {
        self.admission_receipts.push(receipt.clone());
        Ok(())
    }
}
