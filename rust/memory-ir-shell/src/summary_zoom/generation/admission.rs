//! Effect-free admission construction from facts supplied before model execution.

/// Immutable identifiers, authority, source and repository facts supplied before inference.
/// Only the generated candidate payload, content digest and ordered lineage are filled afterward.
pub struct AdmissionIntent {
    /// Reserved distinct artifact identity (never selected by the model).
    pub artifact_id: String,
    /// Preauthorized nonce bound with exact generated content to the admission identity.
    pub admission_nonce: [u8; 32],
    /// Preauthorized nonce bound with the admission identity for idempotency.
    pub idempotency_nonce: [u8; 32],
    /// External authentication fact for the model source.
    pub authenticated: bool,
    /// Authentication decision identity when authenticated.
    pub authentication_digest: Option<[u8; 32]>,
    /// World validity start.
    pub valid_from: Option<i64>,
    /// Exclusive world validity end.
    pub valid_until: Option<i64>,
    /// Source capture time.
    pub captured_at: Option<i64>,
    /// Recorded time.
    pub recorded_at: Option<i64>,
    /// Supplied temporal identity.
    pub temporal_digest: [u8; 32],
    /// Externally admitted sensitivity observation.
    pub sensitivity: crate::ingestion::DecodedSensitivity,
    /// Current authority and parent fixed before model execution.
    pub context: crate::ingestion::AdmissionContext,
    /// Reviewed admission policy.
    pub policy: neural_stream_memory_ir_core::admission::Policy,
    /// Planned repository write with preselected next epoch and transaction identity.
    pub repository: RepositoryIntent,
    /// Reviewed inbound adapter label for the observed admission receipt.
    pub inbound_adapter: String,
}

/// Repository commit facts known before model invocation; content is bound only
/// after output, never represented by a dummy or pretense of persisted bytes.
pub struct RepositoryIntent {
    /// Preselected transaction identity.
    pub transaction_identity: neural_stream_memory_ir_store_core::store::TransactionIdentity,
    /// Preselected request identity.
    pub request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity,
    /// New transition epoch identity.
    pub new_epoch_identity: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Next artifact-set identity.
    pub next_artifact_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Next dependency graph identity.
    pub next_graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Next status-set identity.
    pub next_status_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Repository event identity.
    pub event_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fresh repository commit authority.
    pub authority: neural_stream_memory_ir_store_core::store::AuthorityFacts,
    /// Explicit current repository time.
    pub current_time: i64,
    /// Reviewed repository policy.
    pub policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy,
}

impl RepositoryIntent {
    fn with_content(
        self,
        admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> crate::ingestion::VersionedWriteContext {
        crate::ingestion::VersionedWriteContext {
            admission_identity,
            content_identity,
            transaction_identity: self.transaction_identity,
            request_identity: self.request_identity,
            new_epoch_identity: self.new_epoch_identity,
            next_artifact_set_identity: self.next_artifact_set_identity,
            next_graph_identity: self.next_graph_identity,
            next_status_set_identity: self.next_status_set_identity,
            event_identity: self.event_identity,
            authority: self.authority,
            current_time: self.current_time,
            policy: self.policy,
        }
    }
}

pub(super) fn validate_intent(
    intent: &AdmissionIntent,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), crate::summary_zoom::lineage::Error> {
    if neural_stream_memory_ir_contracts_core::ArtifactId::parse(intent.artifact_id.clone())
        .is_err()
        || intent.admission_nonce == [0; 32]
        || intent.idempotency_nonce == [0; 32]
    {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if intent.context.repository_parent != parent
        || intent.context.policy_identity != candidate.policy
        || intent.policy.policy_identity != candidate.policy
    {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if intent.context.authority.decision_identity != candidate.authority
        || intent.repository.authority.decision_identity != candidate.authority
        || !intent.context.authority.can_admit
    {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if !intent.context.authority.can_persist {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if intent.context.authority.observed_at > intent.repository.current_time
        || intent.context.authority.valid_until <= intent.repository.current_time
        || !intent.repository.authority.can_commit
    {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if !intent.repository.authority.can_publish {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if intent.repository.authority.observed_at > intent.repository.current_time
        || intent.repository.authority.valid_until <= intent.repository.current_time
    {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    debug_assert_eq!(intent.context.repository_parent, parent);
    debug_assert_eq!(intent.context.policy_identity, candidate.policy);
    Ok(())
}

/// Admit `content` as the candidate claim generation publishes: exactly the
/// references readback requires (leaves that share a source name it once),
/// no inputs and no evidence kind.
fn claim(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    content: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    attachment: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    crate::summary_zoom::lineage::Error,
> {
    neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content,
            inputs: Vec::new(),
            references: crate::summary_zoom::lineage::codec::candidate_references(candidate)
                .into_keys()
                .collect(),
            evidence_kind: None,
            attachment_identity: attachment,
        },
    )
    .map_err(|_| crate::summary_zoom::lineage::Error::Binding)
}

/// Refuse, before any source read or model call, a candidate whose references
/// the payload built after inference cannot carry: more than 64, or one
/// identity under two families, such as a test that is also a leaf source.
/// The dry run admits them with placeholder content and no attachment, so
/// only the references can fail it.
pub(super) fn validate_references(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), crate::summary_zoom::lineage::Error> {
    let placeholder = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "generated summary",
        "placeholder before inference",
    )
    .map_err(|_| crate::summary_zoom::lineage::Error::Binding)?;
    claim(candidate, placeholder, None).map(|_| ())
}

fn payload(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    crate::summary_zoom::lineage::Error,
> {
    let generation = candidate
        .generation
        .as_ref()
        .ok_or(crate::summary_zoom::lineage::Error::Binding)?;
    let output = core::str::from_utf8(&generation.output)
        .map_err(|_| crate::summary_zoom::lineage::Error::Binding)?;
    debug_assert!(!output.is_empty());
    let content = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "generated summary",
        output,
    )
    .map_err(|_| crate::summary_zoom::lineage::Error::Binding)?;
    claim(candidate, content, Some(candidate.manifest))
}

pub(super) fn prepare(
    intent: AdmissionIntent,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    revision: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<crate::ingestion::AdmissionRequest, crate::summary_zoom::lineage::Error> {
    let payload = payload(candidate)?;
    let packed = crate::kamacite::families::canonical_payload(&payload)
        .map_err(crate::summary_zoom::lineage::Error::Payload)?;
    let content_digest = *blake3::hash(&packed.canonical_preserves).as_bytes();
    let mut admission = blake3::Hasher::new();
    admission.update(b"neural-stream.summary-generation-admission.v1\n");
    admission.update(&intent.admission_nonce);
    admission.update(intent.artifact_id.as_bytes());
    admission.update(&candidate.manifest.digest_bytes());
    admission.update(&content_digest);
    let admission_digest = *admission.finalize().as_bytes();
    let mut idempotency = blake3::Hasher::new();
    idempotency.update(b"neural-stream.summary-generation-idempotency.v1\n");
    idempotency.update(&intent.idempotency_nonce);
    idempotency.update(&admission_digest);
    let idempotency_digest = *idempotency.finalize().as_bytes();
    let envelope = crate::ingestion::DecodedInboundEnvelope {
        schema: "neural-stream.memory-evidence-input.v1".to_string(),
        adapter_identity: crate::ingestion::KAMACITE_SOURCE_ADAPTER.to_string(),
        role: "derived-summary".to_string(),
        source_role: "model".to_string(),
        admission_digest,
        artifact_id: intent.artifact_id,
        idempotency_digest,
        payload,
        content_digest,
        source_digest: revision.digest_bytes(),
        authenticated: intent.authenticated,
        authentication_digest: intent.authentication_digest,
        provenance_digests: candidate
            .children
            .iter()
            .map(|id| id.digest_bytes())
            .collect(),
        provenance_digest: candidate.manifest.digest_bytes(),
        valid_from: intent.valid_from,
        valid_until: intent.valid_until,
        captured_at: intent.captured_at,
        recorded_at: intent.recorded_at,
        temporal_digest: intent.temporal_digest,
        sensitivity: intent.sensitivity,
    };
    let command = crate::ingestion::map_inbound(envelope, intent.context)
        .map_err(|_| crate::summary_zoom::lineage::Error::Binding)?;
    let repository = intent
        .repository
        .with_content(command.admission_identity, command.content_identity);
    debug_assert_eq!(repository.content_identity, command.content_identity);
    debug_assert_eq!(
        command.role,
        neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
    );
    Ok(crate::ingestion::AdmissionRequest::new(
        command,
        intent.policy,
        repository,
        intent.inbound_adapter,
    ))
}

#[cfg(test)]
#[path = "admission_tests.rs"]
mod tests;
