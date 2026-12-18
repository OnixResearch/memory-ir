/// Exact inbound adapter identity for decoded Kamacite source envelopes.
pub const KAMACITE_SOURCE_ADAPTER: &str = "neural-stream.kamacite-source-envelope.v1";

/// Sensitivity fields retained from one decoded transport envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodedSensitivity {
    /// No restricted value was observed.
    Public,
    /// External policy marked the content as restricted.
    Restricted,
    /// A detector observed a raw secret.
    SecretDetected {
        /// Digest of the detector observation.
        detector_digest: [u8; 32],
    },
    /// A redaction adapter emitted replacement content.
    Redacted {
        /// Original content digest.
        source_content_digest: [u8; 32],
        /// Redaction observation digest.
        redaction_digest: [u8; 32],
        /// Explicit information-loss observation.
        information_loss: bool,
    },
}

/// Parsed transport envelope before mapping into application-owned domain types.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedInboundEnvelope {
    /// Transport schema label.
    pub schema: String,
    /// Adapter identity that decoded the source envelope.
    pub adapter_identity: String,
    /// Declared evidence role label.
    pub role: String,
    /// Observed source role label.
    pub source_role: String,
    /// Complete admission command digest.
    pub admission_digest: [u8; 32],
    /// Stable artifact identity text.
    pub artifact_id: String,
    /// Retry-coalescing digest.
    pub idempotency_digest: [u8; 32],
    /// Payload decoded and validated by the canonical Kamacite adapter.
    pub payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    /// Canonical packed payload digest.
    pub content_digest: [u8; 32],
    /// Raw source identity digest.
    pub source_digest: [u8; 32],
    /// External authentication observation.
    pub authenticated: bool,
    /// External authentication decision digest, when present.
    pub authentication_digest: Option<[u8; 32]>,
    /// Ordered provenance digests retained by the transport.
    pub provenance_digests: Vec<[u8; 32]>,
    /// Digest of complete provenance material.
    pub provenance_digest: [u8; 32],
    /// Supplied beginning of world validity.
    pub valid_from: Option<i64>,
    /// Supplied exclusive end of world validity.
    pub valid_until: Option<i64>,
    /// Source capture time observed by the adapter.
    pub captured_at: Option<i64>,
    /// Shell-observed record time.
    pub recorded_at: Option<i64>,
    /// Digest of complete temporal material.
    pub temporal_digest: [u8; 32],
    /// Sensitivity and redaction observations.
    pub sensitivity: DecodedSensitivity,
}

/// Shell-obtained policy, authority, repository, and replay facts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmissionContext {
    /// Current external authority decision.
    pub authority: neural_stream_memory_ir_core::admission::AuthorityFacts,
    /// Active repository parent observed before admission.
    pub repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed admission policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Bounded prior outcomes loaded through an application port.
    pub prior_admissions: Vec<neural_stream_memory_ir_core::admission::PriorFacts>,
}

/// Bounded inbound mapping error. It preserves unsupported and malformed input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InboundError {
    /// The transport schema is unsupported.
    UnsupportedSchema,
    /// The decoder identity is not the reviewed adapter.
    UnsupportedAdapter,
    /// The role label is unsupported.
    UnsupportedRole,
    /// The source-role label is unsupported.
    UnsupportedSourceRole,
    /// The artifact identity is malformed.
    MalformedArtifactIdentity,
}

/// Map a decoded source envelope and explicit shell facts into one core command.
pub fn map_inbound(
    envelope: DecodedInboundEnvelope,
    context: AdmissionContext,
) -> Result<neural_stream_memory_ir_core::admission::AdmitEvidenceCommand, InboundError> {
    if envelope.schema != "neural-stream.memory-evidence-input.v1" {
        return Err(InboundError::UnsupportedSchema);
    }
    if envelope.adapter_identity != KAMACITE_SOURCE_ADAPTER {
        return Err(InboundError::UnsupportedAdapter);
    }
    let role = match envelope.role.as_str() {
        "observation" => neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation,
        "assertion" => neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion,
        "execution" => neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution,
        "derived-summary" => {
            neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
        }
        _ => return Err(InboundError::UnsupportedRole),
    };
    let source_role = match envelope.source_role.as_str() {
        "instrument" => neural_stream_memory_ir_core::admission::SourceRole::Instrument,
        "principal" => neural_stream_memory_ir_core::admission::SourceRole::Principal,
        "executor" => neural_stream_memory_ir_core::admission::SourceRole::Executor,
        "model" => neural_stream_memory_ir_core::admission::SourceRole::Model,
        _ => return Err(InboundError::UnsupportedSourceRole),
    };
    let artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(envelope.artifact_id)
            .map_err(|_error| InboundError::MalformedArtifactIdentity)?;
    debug_assert!(!artifact_id.as_str().is_empty());
    debug_assert_eq!(envelope.adapter_identity, KAMACITE_SOURCE_ADAPTER);
    Ok(
        neural_stream_memory_ir_core::admission::AdmitEvidenceCommand {
            admission_identity: content(envelope.admission_digest),
            artifact_id,
            idempotency_identity: content(envelope.idempotency_digest),
            role,
            payload: envelope.payload,
            content_identity: content(envelope.content_digest),
            source: neural_stream_memory_ir_core::admission::SourceFacts {
                source_identity: content(envelope.source_digest),
                role: source_role,
                authenticated: envelope.authenticated,
                authentication_identity: envelope.authentication_digest.map(content),
            },
            provenance: envelope
                .provenance_digests
                .into_iter()
                .map(content)
                .collect(),
            provenance_identity: content(envelope.provenance_digest),
            time: neural_stream_memory_ir_core::admission::TimeFacts {
                valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                    from: envelope.valid_from,
                    until: envelope.valid_until,
                },
                captured_at: envelope.captured_at,
                recorded_at: envelope.recorded_at,
                temporal_identity: content(envelope.temporal_digest),
            },
            sensitivity: map_sensitivity(envelope.sensitivity),
            authority: context.authority,
            repository_parent: context.repository_parent,
            policy_identity: context.policy_identity,
            prior_admissions: context.prior_admissions,
        },
    )
}

const fn map_sensitivity(
    value: DecodedSensitivity,
) -> neural_stream_memory_ir_core::admission::SensitivityFacts {
    if let DecodedSensitivity::Public = value {
        return neural_stream_memory_ir_core::admission::SensitivityFacts::Public;
    }
    if let DecodedSensitivity::Restricted = value {
        return neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    }
    map_protected_sensitivity(value)
}

const fn map_protected_sensitivity(
    value: DecodedSensitivity,
) -> neural_stream_memory_ir_core::admission::SensitivityFacts {
    if let DecodedSensitivity::SecretDetected { detector_digest } = value {
        return neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: content(detector_digest),
        };
    }
    map_redacted_sensitivity(value)
}

const fn map_redacted_sensitivity(
    value: DecodedSensitivity,
) -> neural_stream_memory_ir_core::admission::SensitivityFacts {
    let DecodedSensitivity::Redacted {
        source_content_digest,
        redaction_digest,
        information_loss,
    } = value
    else {
        return neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    };
    neural_stream_memory_ir_core::admission::SensitivityFacts::Redacted {
        source_content_identity: content(source_content_digest),
        redaction_identity: content(redaction_digest),
        information_loss,
    }
}

const fn content(bytes: [u8; 32]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(bytes)
}
