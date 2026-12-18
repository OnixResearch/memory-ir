pub type PostCommitHook = fn(&mut TestHost) -> Result<(), &'static str>;

pub struct TestHost {
    pub state: neural_stream_memory_ir_store_core::store::RepositoryState,
    pub atomic_calls: u32,
    pub quarantine_calls: u32,
    pub redaction_calls: u32,
    pub admission_receipts: Vec<neural_stream_memory_ir_shell::ingestion::AdmissionReceipt>,
    pub repository_receipts: Vec<neural_stream_memory_ir_shell::commit::RepositoryReceipt>,
    pub expose_raw: bool,
    pub quarantine_override:
        Option<neural_stream_memory_ir_shell::ingestion::QuarantineObservation>,
    pub redaction_override: Option<neural_stream_memory_ir_shell::ingestion::RedactionObservation>,
    pub fail_admission_receipt: bool,
    pub fail_repository_receipt: bool,
    pub fail_load_state: bool,
    pub fail_redaction: bool,
    pub source_records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    pub source_bytes: Vec<Vec<u8>>,
    pub graph_versions:
        Option<Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Version>>,
    pub graph_edges: Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
    pub graph_lineages: Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    pub graph_witnesses: Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Witness>,
    pub graph_missing: bool,
    pub graph_missing_at_read: Option<u32>,
    pub graph_missing_before_content_read: bool,
    pub graph_missing_before_source_read: bool,
    pub graph_missing_at_source_read_count: Option<u32>,
    pub graph_missing_lineage: bool,
    pub graph_omit_child: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
    pub graph_reads: u32,
    pub scan_replacement_after: Option<u32>,
    pub scan_replacement_records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    pub extra_scan_records_after: Option<u32>,
    pub extra_scan_records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    pub late_source_records: Vec<(neural_stream_memory_ir_query_core::query::Record, Vec<u8>)>,
    pub source_bytes_mismatch_on_read: Option<u32>,
    pub expose_sources_at_node_epoch: bool,
    pub read_epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub read_epoch_sources: Vec<neural_stream_memory_ir_query_core::query::Record>,
    pub canonical: Vec<(
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        neural_stream_memory_ir_shell::commit::CanonicalWrite,
    )>,
    pub canonical_sources: Vec<Vec<neural_stream_memory_ir_query_core::query::Record>>,
    pub source_reads: u32,
    pub source_epoch_override: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub source_content_identity_override:
        Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    pub ignore_source_limit: bool,
    pub fail_current_source_after_read: Option<String>,
    pub content_reads: u32,
    pub query_epochs: Vec<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub accelerator_epochs: Vec<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub atomic_fails: bool,
    pub read_manifest_override: Option<Vec<u8>>,
    pub read_manifest_override_after: Option<u32>,
    pub model_output: Vec<u8>,
    pub ignore_model_output_limit: bool,
    pub model_inputs: Vec<Vec<u8>>,
    pub admission_overrides: Vec<(
        String,
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    )>,
    pub admission_observation_sequences: Vec<(
        String,
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
        Vec<neural_stream_memory_ir_core::summary_zoom::admission::Facts>,
        usize,
    )>,
    pub admission_observations: u32,
    pub fail_node_observation_at_source_read_count: Option<u32>,
    pub fail_policy_identity_for: Option<(
        String,
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
    )>,
    pub admission_audit: Vec<neural_stream_memory_ir_core::summary_zoom::admission::Decision>,
    pub admission_audit_calls: u32,
    pub admission_audit_failure: bool,
    pub epoch_record_time_calls: u32,
    pub withdraw_after_commit: bool,
    pub post_commit_hook: Option<PostCommitHook>,
    pub withdraw_after_model: bool,
    pub withdraw_after_source_read: bool,
    pub missing_epoch_receipt: bool,
    pub mismatched_epoch_receipt: bool,
    pub candidate_family_override:
        Option<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily>,
    pub candidate_status_override: Option<neural_stream_memory_ir_contracts_core::ArtifactStatus>,
    pub candidate_sensitivity_override: Option<neural_stream_memory_ir_contracts_core::Sensitivity>,
}

impl TestHost {
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self {
            state: neural_stream_memory_ir_store_core::store::RepositoryState {
                active_epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
                    super::epoch(2),
                    Some(super::epoch(1)),
                    super::identity(30),
                    super::identity(31),
                    super::identity(32),
                ),
                retained_epochs: vec![neural_stream_memory_ir_store_core::store::Epoch::bind(
                    super::epoch(1),
                    None,
                    super::identity(33),
                    super::identity(34),
                    super::identity(35),
                )],
                artifacts: vec![super::artifact("source-evidence", 36)?],
                prior_outcomes: Vec::new(),
            },
            atomic_calls: 0,
            quarantine_calls: 0,
            redaction_calls: 0,
            admission_receipts: Vec::new(),
            repository_receipts: Vec::new(),
            expose_raw: false,
            quarantine_override: None,
            redaction_override: None,
            fail_admission_receipt: false,
            fail_repository_receipt: false,
            fail_load_state: false,
            fail_redaction: false,
            source_records: Vec::new(),
            source_bytes: Vec::new(),
            graph_versions: None,
            graph_edges: Vec::new(),
            graph_lineages: Vec::new(),
            graph_witnesses: Vec::new(),
            graph_missing: false,
            graph_missing_at_read: None,
            graph_missing_before_content_read: false,
            graph_missing_before_source_read: false,
            graph_missing_at_source_read_count: None,
            graph_missing_lineage: false,
            graph_omit_child: None,
            graph_reads: 0,
            scan_replacement_after: None,
            scan_replacement_records: Vec::new(),
            extra_scan_records_after: None,
            extra_scan_records: Vec::new(),
            late_source_records: Vec::new(),
            source_bytes_mismatch_on_read: None,
            expose_sources_at_node_epoch: false,
            read_epoch: None,
            read_epoch_sources: Vec::new(),
            canonical: Vec::new(),
            canonical_sources: Vec::new(),
            source_reads: 0,
            source_epoch_override: None,
            source_content_identity_override: None,
            ignore_source_limit: false,
            fail_current_source_after_read: None,
            content_reads: 0,
            query_epochs: Vec::new(),
            accelerator_epochs: Vec::new(),
            atomic_fails: false,
            read_manifest_override: None,
            read_manifest_override_after: None,
            model_output: Vec::new(),
            ignore_model_output_limit: false,
            model_inputs: Vec::new(),
            admission_overrides: Vec::new(),
            admission_observation_sequences: Vec::new(),
            admission_observations: 0,
            fail_node_observation_at_source_read_count: None,
            fail_policy_identity_for: None,
            admission_audit: Vec::new(),
            admission_audit_calls: 0,
            admission_audit_failure: false,
            epoch_record_time_calls: 0,
            withdraw_after_commit: false,
            post_commit_hook: None,
            withdraw_after_model: false,
            withdraw_after_source_read: false,
            missing_epoch_receipt: false,
            mismatched_epoch_receipt: false,
            candidate_family_override: None,
            candidate_status_override: None,
            candidate_sensitivity_override: None,
        })
    }
}

impl neural_stream_memory_ir_shell::commit::AtomicCommitPort for TestHost {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[neural_stream_memory_ir_shell::commit::CanonicalWrite],
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AtomicObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let _plan_observation = Vec::from([plan.transaction_identity]);
        self.atomic_calls = self.atomic_calls.saturating_add(1);
        if self.atomic_fails {
            return Ok(neural_stream_memory_ir_shell::commit::AtomicObservation {
                transaction_identity: plan.transaction_identity,
                transition_epoch: plan.epoch.identity(),
                phases: vec![
                    neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
                    neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit,
                ],
                adapter_identity: "fixture-atomic.v1".to_string(),
                canonical_content: Vec::new(),
                canonical_manifests: Vec::new(),
            });
        }
        self.state.artifacts.extend(plan.artifact_writes.clone());
        self.state.retained_epochs.push(plan.epoch);
        let mut original_sources = self.source_records.clone();
        original_sources.sort_by(|left, right| {
            (left.content_identity, &left.artifact_id)
                .cmp(&(right.content_identity, &right.artifact_id))
        });
        self.canonical_sources
            .extend(canonical.iter().map(|_| original_sources.clone()));
        self.canonical.extend(
            canonical
                .iter()
                .cloned()
                .map(|write| (plan.epoch.identity(), write)),
        );
        if let Some(hook) = self.post_commit_hook.take() {
            hook(self).map_err(|_| {
                neural_stream_memory_ir_shell::commit::ExecutionFailure::FixtureInput
            })?;
        }
        Ok(neural_stream_memory_ir_shell::commit::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases: vec![
                neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
                neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
            ],
            adapter_identity: "fixture-atomic.v1".to_string(),
            canonical_content: canonical
                .iter()
                .map(|write| write.content_identity())
                .collect(),
            canonical_manifests: canonical
                .iter()
                .map(|write| write.manifest_identity())
                .collect(),
        })
    }
}

impl neural_stream_memory_ir_shell::commit::AuthorityPort for TestHost {
    fn current_authority(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AuthorityObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let _authority_observation = Vec::from([plan.authority_decision_identity]);
        Ok(
            neural_stream_memory_ir_shell::commit::AuthorityObservation {
                facts: super::repository_authority(),
                binding_identity: "fixture-animus-authority.v1".to_string(),
                current_time: 110,
            },
        )
    }
}

impl neural_stream_memory_ir_shell::commit::ActivePointerPort for TestHost {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::PointerObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let _publication_observation = Vec::from([request.epoch]);
        if let Some(epoch) = self
            .state
            .retained_epochs
            .iter()
            .find(|epoch| epoch.identity() == request.epoch)
        {
            let previous = self.state.active_epoch;
            self.state.active_epoch = *epoch;
            self.state
                .retained_epochs
                .retain(|item| item.identity() != request.epoch);
            if !self
                .state
                .retained_epochs
                .iter()
                .any(|item| item.identity() == previous.identity())
            {
                self.state.retained_epochs.push(previous);
            }
        }
        Ok(neural_stream_memory_ir_shell::commit::PointerObservation {
            epoch: request.epoch,
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            adapter_identity: neural_stream_memory_ir_shell::commit::ADAPTER_ID.to_string(),
            durability_observed: true,
        })
    }
}

impl neural_stream_memory_ir_shell::ingestion::QuarantinePort for TestHost {
    fn quarantine(
        &mut self,
        plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<
        neural_stream_memory_ir_shell::ingestion::QuarantineObservation,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    > {
        let _quarantine_observation = Vec::from([plan.admission_identity]);
        self.quarantine_calls = self.quarantine_calls.saturating_add(1);
        if let Some(observation) = &self.quarantine_override {
            return Ok(observation.clone());
        }
        Ok(
            neural_stream_memory_ir_shell::ingestion::QuarantineObservation {
                admission_identity: plan.admission_identity,
                content_identity: plan.content_identity,
                quarantine_identity: super::identity(80),
                adapter_identity: "fixture-quarantine.v1".to_string(),
                stored: true,
                retrieval_exposed: self.expose_raw,
            },
        )
    }
}

impl neural_stream_memory_ir_shell::ingestion::RedactionPort for TestHost {
    fn redact(
        &mut self,
        command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        _quarantine: &neural_stream_memory_ir_shell::ingestion::QuarantineObservation,
    ) -> Result<
        neural_stream_memory_ir_shell::ingestion::RedactionObservation,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    > {
        self.redaction_calls = self.redaction_calls.saturating_add(1);
        if self.fail_redaction {
            return Err(
                neural_stream_memory_ir_shell::ingestion::OperationFailure::RedactionAdapter,
            );
        }
        if let Some(observation) = &self.redaction_override {
            return Ok(observation.clone());
        }
        let redacted_payload = super::payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
            "[credential redacted]",
        )
        .map_err(|_error| neural_stream_memory_ir_shell::ingestion::OperationFailure::Fixture)?;
        Ok(
            neural_stream_memory_ir_shell::ingestion::RedactionObservation {
                source_content_identity: command.content_identity,
                redacted_content_identity: super::identity(82),
                redacted_admission_identity: super::identity(81),
                redacted_idempotency_identity: super::identity(83),
                redaction_identity: super::identity(84),
                redacted_payload,
                adapter_identity:
                    neural_stream_memory_ir_shell::ingestion::VALENCE_REDACTION_ADAPTER.to_string(),
                information_loss: true,
                raw_retrieval_exposed: self.expose_raw,
            },
        )
    }
}
