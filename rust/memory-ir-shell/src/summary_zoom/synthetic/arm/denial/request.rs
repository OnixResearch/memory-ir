use super::*;

pub(super) struct Inputs<'a> {
    pub config: &'a super::super::super::host::Config,
    pub artifact: &'a ArtifactId,
    pub parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
}

pub(super) fn assemble(inputs: Inputs<'_>) -> Result<crate::ingestion::AdmissionRequest, Failure> {
    let content = inputs.candidate.content;
    let binding = prepare_binding(inputs);
    let admission_digest = binding.envelope.admission_digest;
    let command = crate::ingestion::map_inbound(binding.envelope, binding.context)
        .map_err(|_| Failure::Invalid("forged admission transport invalid"))?;
    Ok(crate::ingestion::AdmissionRequest::new(
        command,
        binding.policy,
        versioned_context(binding.repository, content, admission_digest),
        binding.inbound_adapter,
    ))
}

fn prepare_binding(inputs: Inputs<'_>) -> BoundEnvelope {
    let intent = super::super::super::authority::admission_grant(
        inputs.config,
        inputs.artifact,
        super::super::super::authority::AdmissionEpochs {
            parent: inputs.parent,
            next: inputs.next,
            recorded_minute: inputs.config.current_minute,
        },
    );
    bind_intent(inputs, intent)
}

fn bind_intent(
    inputs: Inputs<'_>,
    intent: crate::summary_zoom::generation::AdmissionIntent,
) -> BoundEnvelope {
    let admission_digest = forged_admission_digest(&intent, inputs.artifact, inputs.candidate);
    let idempotency_digest = idempotency_digest(&intent, admission_digest);
    bound_envelope(
        intent,
        inputs.candidate,
        inputs.payload,
        Digests {
            admission: admission_digest,
            idempotency: idempotency_digest,
        },
    )
}

struct BoundEnvelope {
    envelope: crate::ingestion::DecodedInboundEnvelope,
    context: crate::ingestion::AdmissionContext,
    policy: neural_stream_memory_ir_core::admission::Policy,
    repository: crate::summary_zoom::generation::RepositoryIntent,
    inbound_adapter: String,
}

struct Digests {
    admission: [u8; 32],
    idempotency: [u8; 32],
}

fn bound_envelope(
    intent: crate::summary_zoom::generation::AdmissionIntent,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    digests: Digests,
) -> BoundEnvelope {
    BoundEnvelope {
        envelope: crate::ingestion::DecodedInboundEnvelope {
            schema: "neural-stream.memory-evidence-input.v1".to_owned(),
            adapter_identity: crate::ingestion::KAMACITE_SOURCE_ADAPTER.to_owned(),
            role: "derived-summary".to_owned(),
            source_role: "model".to_owned(),
            admission_digest: digests.admission,
            artifact_id: intent.artifact_id,
            idempotency_digest: digests.idempotency,
            payload,
            content_digest: candidate.content.digest_bytes(),
            source_digest: super::super::super::model::REVISION.digest_bytes(),
            authenticated: intent.authenticated,
            authentication_digest: intent.authentication_digest,
            provenance_digests: candidate
                .children
                .iter()
                .map(|identity| identity.digest_bytes())
                .collect(),
            provenance_digest: candidate.manifest.digest_bytes(),
            valid_from: intent.valid_from,
            valid_until: intent.valid_until,
            captured_at: intent.captured_at,
            recorded_at: intent.recorded_at,
            temporal_digest: intent.temporal_digest,
            sensitivity: intent.sensitivity,
        },
        context: intent.context,
        policy: intent.policy,
        repository: intent.repository,
        inbound_adapter: intent.inbound_adapter,
    }
}

fn idempotency_digest(
    intent: &crate::summary_zoom::generation::AdmissionIntent,
    admission_digest: [u8; 32],
) -> [u8; 32] {
    let mut idempotency_hash = blake3::Hasher::new();
    idempotency_hash.update(b"neural-stream.summary-generation-idempotency.v1\n");
    idempotency_hash.update(&intent.idempotency_nonce);
    idempotency_hash.update(&admission_digest);
    *idempotency_hash.finalize().as_bytes()
}

fn versioned_context(
    repository: crate::summary_zoom::generation::RepositoryIntent,
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    admission_digest: [u8; 32],
) -> crate::ingestion::VersionedWriteContext {
    crate::ingestion::VersionedWriteContext {
        admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            admission_digest,
        ),
        content_identity,
        transaction_identity: repository.transaction_identity,
        request_identity: repository.request_identity,
        new_epoch_identity: repository.new_epoch_identity,
        next_artifact_set_identity: repository.next_artifact_set_identity,
        next_graph_identity: repository.next_graph_identity,
        next_status_set_identity: repository.next_status_set_identity,
        event_identity: repository.event_identity,
        authority: repository.authority,
        current_time: repository.current_time,
        policy: repository.policy,
    }
}

fn forged_admission_digest(
    intent: &crate::summary_zoom::generation::AdmissionIntent,
    artifact: &ArtifactId,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> [u8; 32] {
    let mut admission_hash = blake3::Hasher::new();
    admission_hash.update(b"neural-stream.summary-generation-admission.v1\n");
    admission_hash.update(&intent.admission_nonce);
    admission_hash.update(artifact.as_str().as_bytes());
    admission_hash.update(&candidate.manifest.digest_bytes());
    admission_hash.update(&candidate.content.digest_bytes());
    *admission_hash.finalize().as_bytes()
}
