pub(super) fn intent_for(
    name: &str,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    next: u8,
) -> Result<neural_stream_memory_ir_shell::summary_zoom::generation::AdmissionIntent, &'static str>
{
    let envelope = super::super::ingestion_support::envelope()?;
    let admission_nonce = *blake3::hash(name.as_bytes()).as_bytes();
    let mut context = super::super::ingestion_support::admission_context();
    context.repository_parent = parent;
    let repository = neural_stream_memory_ir_shell::summary_zoom::generation::RepositoryIntent {
        new_epoch_identity: super::super::support::epoch(next),
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                super::super::support::id(next.saturating_add(1)),
            ),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            super::super::support::id(next.saturating_add(2)),
        ),
        next_artifact_set_identity: super::super::support::id(23),
        next_graph_identity: super::super::support::id(24),
        next_status_set_identity: super::super::support::id(25),
        event_identity: super::super::support::id(26),
        authority: super::super::ingestion_support::repository_authority(),
        current_time: 110,
        policy: super::super::ingestion_support::repository_policy(),
    };
    debug_assert_eq!(
        context.authority.decision_identity,
        repository.authority.decision_identity
    );
    debug_assert_eq!(context.policy_identity, repository.policy.policy_identity);
    Ok(
        neural_stream_memory_ir_shell::summary_zoom::generation::AdmissionIntent {
            artifact_id: name.to_string(),
            admission_nonce,
            idempotency_nonce: *blake3::hash(admission_nonce.as_slice()).as_bytes(),
            authenticated: envelope.authenticated,
            authentication_digest: envelope.authentication_digest,
            valid_from: envelope.valid_from,
            valid_until: envelope.valid_until,
            captured_at: envelope.captured_at,
            recorded_at: envelope.recorded_at,
            temporal_digest: envelope.temporal_digest,
            sensitivity: envelope.sensitivity,
            context,
            policy: super::super::ingestion_support::admission_policy(),
            repository,
            inbound_adapter: "fixture-inbound".to_string(),
        },
    )
}

pub(super) fn template() -> neural_stream_memory_ir_core::summary_zoom::generation::Template {
    neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed,
        prefix: b"Summarize only these admitted spans:\n".to_vec(),
        separator: b"\n".to_vec(),
        suffix: b"\nEnd.".to_vec(),
    }
}

pub(super) const DECODING: neural_stream_memory_ir_core::summary_zoom::generation::Decoding =
    neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
        max_output_tokens: 32,
        temperature_ppm: 100_000,
        top_p_ppm: 900_000,
        top_k: 0,
        seed: 17,
    };

pub(super) fn node_selection(
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    epoch: u8,
) -> neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
    let mut request = source.clone();
    request.epoch = super::super::support::epoch(epoch);
    request.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    request.filters.statuses =
        vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection { request, policy }
}

pub(super) fn invocation(
    template: neural_stream_memory_ir_core::summary_zoom::generation::Template,
) -> neural_stream_memory_ir_shell::summary_zoom::generation::Invocation {
    neural_stream_memory_ir_shell::summary_zoom::generation::Invocation {
        template,
        model_revision: super::super::support::id(80),
        decoding: DECODING,
    }
}

pub(super) fn inspect(
    host: &mut super::super::ingestion_support::TestHost,
    source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    name: &str,
) -> Result<
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
> {
    let node = node_selection(&source, policy, 22);
    let mut read = node.request;
    read.epoch = epoch;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
        .map_err(|_| neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Binding)?;
    neural_stream_memory_ir_shell::summary_zoom::lineage::inspect(
        host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
            request: source,
            policy,
        },
        &artifact,
    )
}
