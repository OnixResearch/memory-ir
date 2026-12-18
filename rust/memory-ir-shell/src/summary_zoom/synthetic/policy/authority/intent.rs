pub struct AdmissionEpochs {
    pub parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub recorded_minute: i64,
}

pub fn admission_grant(
    config: &super::super::host::Config,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    epochs: AdmissionEpochs,
) -> super::super::super::generation::AdmissionIntent {
    let AdmissionEpochs {
        parent,
        next,
        recorded_minute,
    } = epochs;
    assert!(recorded_minute >= 0);
    assert!(recorded_minute <= 120);
    let node_label = artifact.as_str().as_bytes();
    let nonce = *blake3::hash(node_label).as_bytes();
    let repository = repository_request(config, node_label, next);
    super::super::super::generation::AdmissionIntent {
        artifact_id: artifact.as_str().to_owned(),
        admission_nonce: nonce,
        idempotency_nonce: *blake3::hash(&nonce).as_bytes(),
        authenticated: true,
        authentication_digest: Some(
            *blake3::hash(b"synthetic pinned local GGUF admission").as_bytes(),
        ),
        valid_from: Some(0),
        valid_until: Some(120),
        captured_at: Some(recorded_minute),
        recorded_at: Some(recorded_minute),
        temporal_digest: *blake3::hash(&recorded_minute.to_le_bytes()).as_bytes(),
        sensitivity: crate::ingestion::DecodedSensitivity::Public,
        context: admission_context(config, parent),
        policy: admission_policy(config),
        repository,
        inbound_adapter: "synthetic-private-gguf.v1".to_string(),
    }
}

fn admission_policy(
    config: &super::super::host::Config,
) -> neural_stream_memory_ir_core::admission::Policy {
    neural_stream_memory_ir_core::admission::Policy {
        policy_identity: config.query_policy_identity,
        max_provenance: 64,
        max_prior_admissions: 64,
        max_input_age_seconds: 3600,
        max_future_skew_seconds: 0,
        quarantine_restricted: true,
        allow_redacted: false,
    }
}

fn admission_context(
    config: &super::super::host::Config,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> crate::ingestion::AdmissionContext {
    crate::ingestion::AdmissionContext {
        authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
            decision_identity: config.query_authority_identity,
            allowed_roles: vec![
                neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
            ],
            can_admit: true,
            can_persist: true,
            observed_at: 0,
            valid_until: 120,
        },
        repository_parent: parent,
        policy_identity: config.query_policy_identity,
        prior_admissions: Vec::new(),
    }
}

fn repository_request(
    config: &super::super::host::Config,
    node_label: &[u8],
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> super::super::super::generation::RepositoryIntent {
    super::super::super::generation::RepositoryIntent {
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                node_identity(node_label, b":txn"),
            ),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            node_identity(node_label, b":request"),
        ),
        new_epoch_identity: next,
        next_artifact_set_identity: node_identity(node_label, b":artifact-set"),
        next_graph_identity: node_identity(node_label, b":graph"),
        next_status_set_identity: node_identity(node_label, b":status-set"),
        event_identity: node_identity(node_label, b":event"),
        authority: config.publication_authority,
        current_time: config.current_minute,
        policy: repository_policy(config),
    }
}

fn repository_policy(
    config: &super::super::host::Config,
) -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
    neural_stream_memory_ir_store_core::store::RepositoryPolicy {
        policy_identity: config.query_policy_identity,
        max_artifact_writes: 8,
        max_edge_changes: 8,
        max_status_changes: 8,
        max_events: 8,
        max_retained_epochs: 64,
        max_artifacts: 64,
        max_prior_outcomes: 64,
    }
}

fn node_identity(
    node_label: &[u8],
    suffix: &[u8],
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut hasher = blake3::Hasher::new();
    hasher.update(node_label);
    hasher.update(suffix);
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *hasher.finalize().as_bytes(),
    )
}
