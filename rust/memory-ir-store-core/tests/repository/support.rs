pub(crate) const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(crate) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(content(byte))
}

pub(crate) fn artifact(
    name: &str,
    byte: u8,
    is_evidence: bool,
) -> Result<
    neural_stream_memory_ir_store_core::store::ArtifactRecord,
    neural_stream_memory_ir_contracts_core::DomainError,
> {
    Ok(neural_stream_memory_ir_store_core::store::ArtifactRecord {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)?,
        content_identity: content(byte),
        is_evidence,
    })
}

pub(crate) fn state() -> Result<
    neural_stream_memory_ir_store_core::store::RepositoryState,
    neural_stream_memory_ir_contracts_core::DomainError,
> {
    Ok(neural_stream_memory_ir_store_core::store::RepositoryState {
        active_epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
            epoch(2),
            Some(epoch(1)),
            content(3),
            content(4),
            content(5),
        ),
        retained_epochs: vec![neural_stream_memory_ir_store_core::store::Epoch::bind(
            epoch(1),
            None,
            content(6),
            content(7),
            content(8),
        )],
        artifacts: vec![artifact("source", 10, true)?],
        prior_outcomes: Vec::new(),
    })
}

pub(crate) const fn authority() -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: content(40),
        can_commit: true,
        can_publish: true,
        can_rollback: true,
        observed_at: 100,
        valid_until: 200,
    }
}

pub(crate) const fn policy() -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
    neural_stream_memory_ir_store_core::store::RepositoryPolicy {
        policy_identity: content(41),
        max_artifact_writes: 8,
        max_edge_changes: 8,
        max_status_changes: 8,
        max_events: 8,
        max_retained_epochs: 8,
        max_artifacts: 32,
        max_prior_outcomes: 8,
    }
}

pub(crate) fn request() -> Result<
    neural_stream_memory_ir_store_core::store::TransactionRequest,
    neural_stream_memory_ir_contracts_core::DomainError,
> {
    Ok(
        neural_stream_memory_ir_store_core::store::TransactionRequest {
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    content(20),
                ),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    content(21),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(content(
                    22,
                )),
            expected_parent: epoch(2),
            new_epoch_identity: epoch(23),
            next_artifact_set_identity: content(24),
            next_graph_identity: content(25),
            next_status_set_identity: content(26),
            artifact_writes: vec![artifact("new", 30, false)?],
            edge_changes: vec![neural_stream_memory_ir_store_core::store::EdgeChange {
                source: neural_stream_memory_ir_contracts_core::ArtifactId::parse("source")?,
                target: neural_stream_memory_ir_contracts_core::ArtifactId::parse("new")?,
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Add,
            }],
            status_changes: vec![neural_stream_memory_ir_store_core::store::StatusChange {
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("new")?,
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            }],
            events: vec![neural_stream_memory_ir_store_core::store::EventChange {
                event_identity: content(31),
                kind: neural_stream_memory_ir_store_core::store::EventKind::CommitPlanned,
            }],
            mode: neural_stream_memory_ir_store_core::store::TransactionMode::Commit,
            authority: authority(),
            current_time: Some(150),
        },
    )
}
