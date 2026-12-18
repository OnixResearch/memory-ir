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

fn draft(
    kind: Option<neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind>,
    references: Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactReference>,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::PayloadDraft, &'static str> {
    Ok(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: text("bounded evidence payload")?,
            inputs: Vec::new(),
            references,
            evidence_kind: kind,
            attachment_identity: None,
        },
    )
}

pub fn payload(
    role: neural_stream_memory_ir_core::admission::EvidenceInputRole,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload, &'static str> {
    if role == neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation {
        return evidence_payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation,
        );
    }
    if role == neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion {
        return evidence_payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion,
        );
    }
    if role == neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution {
        return evidence_payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
        );
    }
    candidate_payload()
}

fn evidence_payload(
    kind: neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::admit_evidence(draft(
        Some(kind),
        Vec::new(),
    )?)
    .map_err(|_error| "payload must validate")
}

fn candidate_payload(
) -> Result<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload, &'static str> {
    let reference = neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        identity(70),
    );
    neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(draft(
        None,
        vec![reference],
    )?)
    .map_err(|_error| "payload must validate")
}

pub const fn source_role(
    role: neural_stream_memory_ir_core::admission::EvidenceInputRole,
) -> neural_stream_memory_ir_core::admission::SourceRole {
    match role {
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation => {
            neural_stream_memory_ir_core::admission::SourceRole::Instrument
        }
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion => {
            neural_stream_memory_ir_core::admission::SourceRole::Principal
        }
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution => {
            neural_stream_memory_ir_core::admission::SourceRole::Executor
        }
        neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary => {
            neural_stream_memory_ir_core::admission::SourceRole::Model
        }
    }
}

pub const fn policy() -> neural_stream_memory_ir_core::admission::Policy {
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

pub fn command(
    role: neural_stream_memory_ir_core::admission::EvidenceInputRole,
) -> Result<neural_stream_memory_ir_core::admission::AdmitEvidenceCommand, &'static str> {
    Ok(
        neural_stream_memory_ir_core::admission::AdmitEvidenceCommand {
            admission_identity: identity(1),
            artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("evidence-1")
                .map_err(|_error| "artifact identity must validate")?,
            idempotency_identity: identity(2),
            role,
            payload: payload(role)?,
            content_identity: identity(3),
            source: neural_stream_memory_ir_core::admission::SourceFacts {
                source_identity: identity(4),
                role: source_role(role),
                authenticated: true,
                authentication_identity: Some(identity(5)),
            },
            provenance: vec![identity(70)],
            provenance_identity: identity(6),
            time: neural_stream_memory_ir_core::admission::TimeFacts {
                valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                    from: Some(90),
                    until: Some(300),
                },
                captured_at: Some(100),
                recorded_at: Some(110),
                temporal_identity: identity(7),
            },
            sensitivity: neural_stream_memory_ir_core::admission::SensitivityFacts::Public,
            authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
                decision_identity: identity(8),
                allowed_roles: vec![role],
                can_admit: true,
                can_persist: true,
                observed_at: 100,
                valid_until: 200,
            },
            repository_parent: epoch(9),
            policy_identity: identity(40),
            prior_admissions: Vec::new(),
        },
    )
}
