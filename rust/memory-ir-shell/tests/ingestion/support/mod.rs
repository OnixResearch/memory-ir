mod adapter;
mod zoom;

pub use adapter::TestHost;

impl neural_stream_memory_ir_shell::commit::StatePort for TestHost {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let _state_observation = Vec::from([self.state.active_epoch.identity()]);
        if self.fail_load_state {
            return Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::LoadState);
        }
        Ok(self.state.clone())
    }
}

impl neural_stream_memory_ir_shell::commit::ReceiptPort for TestHost {
    fn record_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::commit::RepositoryReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::commit::ExecutionFailure> {
        if self.fail_repository_receipt {
            return Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::ReceiptAdapter);
        }
        self.repository_receipts.push(receipt.clone());
        Ok(())
    }
}

impl neural_stream_memory_ir_shell::ingestion::AdmissionReceiptPort for TestHost {
    fn record_admission_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::ingestion::AdmissionReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::ingestion::OperationFailure> {
        if self.fail_admission_receipt {
            return Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ReceiptAdapter);
        }
        self.admission_receipts.push(receipt.clone());
        Ok(())
    }
}

pub type TestResult = Result<(), &'static str>;

pub const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_error| "domain text must validate")
}

pub fn payload(
    kind: neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind,
    content: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::admit_evidence(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: text(content)?,
            inputs: Vec::new(),
            references: Vec::new(),
            evidence_kind: Some(kind),
            attachment_identity: None,
        },
    )
    .map_err(|_error| "payload must validate")
}

pub fn envelope()
-> Result<neural_stream_memory_ir_shell::ingestion::DecodedInboundEnvelope, &'static str> {
    Ok(
        neural_stream_memory_ir_shell::ingestion::DecodedInboundEnvelope {
            schema: "neural-stream.memory-evidence-input.v1".to_string(),
            adapter_identity: neural_stream_memory_ir_shell::ingestion::KAMACITE_SOURCE_ADAPTER
                .to_string(),
            role: "execution".to_string(),
            source_role: "executor".to_string(),
            admission_digest: [1; 32],
            artifact_id: "evidence-input-1".to_string(),
            idempotency_digest: [2; 32],
            payload: payload(
                neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
                "observed tool result",
            )?,
            content_digest: [3; 32],
            source_digest: [4; 32],
            authenticated: true,
            authentication_digest: Some([5; 32]),
            provenance_digests: vec![[70; 32]],
            provenance_digest: [6; 32],
            valid_from: Some(90),
            valid_until: Some(300),
            captured_at: Some(100),
            recorded_at: Some(110),
            temporal_digest: [7; 32],
            sensitivity: neural_stream_memory_ir_shell::ingestion::DecodedSensitivity::Public,
        },
    )
}

pub fn admission_policy() -> neural_stream_memory_ir_core::admission::Policy {
    neural_stream_memory_ir_core::admission::Policy {
        policy_identity: identity(40),
        max_provenance: 8,
        max_prior_admissions: 16,
        max_input_age_seconds: 1_000,
        max_future_skew_seconds: 10,
        quarantine_restricted: true,
        allow_redacted: true,
    }
}

pub fn admission_context() -> neural_stream_memory_ir_shell::ingestion::AdmissionContext {
    neural_stream_memory_ir_shell::ingestion::AdmissionContext {
        authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
            decision_identity: identity(8),
            allowed_roles: vec![
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation,
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion,
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution,
                neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
            ],
            can_admit: true,
            can_persist: true,
            observed_at: 100,
            valid_until: 200,
        },
        repository_parent: epoch(2),
        policy_identity: identity(40),
        prior_admissions: Vec::new(),
    }
}

pub fn mapped_command()
-> Result<neural_stream_memory_ir_core::admission::AdmitEvidenceCommand, &'static str> {
    neural_stream_memory_ir_shell::ingestion::map_inbound(envelope()?, admission_context())
        .map_err(|_error| "inbound envelope must map")
}

pub const fn repository_policy() -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
    neural_stream_memory_ir_store_core::store::RepositoryPolicy {
        policy_identity: identity(40),
        max_artifact_writes: 8,
        max_edge_changes: 8,
        max_status_changes: 8,
        max_events: 8,
        max_retained_epochs: 8,
        max_artifacts: 32,
        max_prior_outcomes: 8,
    }
}

pub fn write_context(
    admission: neural_stream_memory_ir_contracts_core::ContentIdentity,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_shell::ingestion::VersionedWriteContext {
    neural_stream_memory_ir_shell::ingestion::VersionedWriteContext {
        admission_identity: admission,
        content_identity: content,
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(identity(
                20,
            )),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            identity(21),
        ),
        new_epoch_identity: epoch(22),
        next_artifact_set_identity: identity(23),
        next_graph_identity: identity(24),
        next_status_set_identity: identity(25),
        event_identity: identity(26),
        authority: repository_authority(),
        current_time: 110,
        policy: repository_policy(),
    }
}

pub const fn repository_authority() -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: identity(8),
        can_commit: true,
        can_publish: true,
        can_rollback: false,
        observed_at: 100,
        valid_until: 200,
    }
}

fn artifact(
    name: &str,
    byte: u8,
) -> Result<neural_stream_memory_ir_store_core::store::ArtifactRecord, &'static str> {
    Ok(neural_stream_memory_ir_store_core::store::ArtifactRecord {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| "artifact identity must validate")?,
        content_identity: identity(byte),
        is_evidence: true,
    })
}
