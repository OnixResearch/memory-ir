pub(super) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(super) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

pub(super) fn payload(
    content: &str,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    super::super::issue::OperationFailure,
> {
    let text =
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", content)
            .map_err(|_error| super::super::issue::OperationFailure::Fixture)?;
    neural_stream_memory_ir_contracts_core::contracts::admit_evidence(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: text,
            inputs: Vec::new(),
            references: Vec::new(),
            evidence_kind: Some(
                neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
            ),
            attachment_identity: None,
        },
    )
    .map_err(|_error| super::super::issue::OperationFailure::Fixture)
}

pub(super) fn envelope()
-> Result<super::super::adapter::DecodedInboundEnvelope, super::super::issue::OperationFailure> {
    Ok(super::super::adapter::DecodedInboundEnvelope {
        schema: "neural-stream.memory-evidence-input.v1".to_string(),
        adapter_identity: super::super::adapter::KAMACITE_SOURCE_ADAPTER.to_string(),
        role: "execution".to_string(),
        source_role: "executor".to_string(),
        admission_digest: [1; 32],
        artifact_id: "campaign-evidence".to_string(),
        idempotency_digest: [2; 32],
        payload: payload("observed campaign result")?,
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
        sensitivity: super::super::adapter::DecodedSensitivity::Public,
    })
}

pub(super) fn command() -> Result<
    neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    super::super::issue::OperationFailure,
> {
    super::super::adapter::map_inbound(envelope()?, context()).map_err(Into::into)
}

pub(super) fn context() -> super::super::adapter::AdmissionContext {
    super::super::adapter::AdmissionContext {
        authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
            decision_identity: identity(8),
            allowed_roles: vec![
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution,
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

pub(super) const fn admission_policy() -> neural_stream_memory_ir_core::admission::Policy {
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

pub(super) const fn repository_policy()
-> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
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

pub(super) const fn repository_authority()
-> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: identity(8),
        can_commit: true,
        can_publish: true,
        can_rollback: false,
        observed_at: 100,
        valid_until: 200,
    }
}

pub(super) fn request(
    command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    final_admission: neural_stream_memory_ir_contracts_core::ContentIdentity,
    final_content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> super::super::flow::AdmissionRequest {
    super::super::flow::AdmissionRequest::new(
        command,
        admission_policy(),
        super::super::repository::VersionedWriteContext {
            admission_identity: final_admission,
            content_identity: final_content,
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    identity(20),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(identity(
                    21,
                )),
            new_epoch_identity: epoch(22),
            next_artifact_set_identity: identity(23),
            next_graph_identity: identity(24),
            next_status_set_identity: identity(25),
            event_identity: identity(26),
            authority: repository_authority(),
            current_time: 110,
            policy: repository_policy(),
        },
        super::super::adapter::KAMACITE_SOURCE_ADAPTER.to_string(),
    )
}

pub(super) fn prior(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
) -> neural_stream_memory_ir_core::admission::PriorFacts {
    neural_stream_memory_ir_core::admission::PriorFacts {
        admission_identity: command.admission_identity,
        idempotency_identity: command.idempotency_identity,
        artifact_id: command.artifact_id.clone(),
        role: command.role,
        content_identity: command.content_identity,
        source_identity: command.source.source_identity,
        provenance_identity: command.provenance_identity,
        temporal_identity: command.time.temporal_identity,
        receipt_identity: identity(90),
        outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
    }
}
