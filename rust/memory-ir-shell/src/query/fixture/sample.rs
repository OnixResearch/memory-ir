pub(super) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(super) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

pub(super) fn text(
    value: &str,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::DomainText,
    super::super::issue::OperationFailure,
> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_| super::super::issue::OperationFailure::Fixture)
}

pub(super) const fn policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_families: 4,
        max_statuses: 4,
        max_fields: 4,
        max_authority_scopes: 4,
        max_page_items: 8,
        max_total_items: 16,
        max_scan_items: 32,
    }
}

pub(super) fn request()
-> Result<neural_stream_memory_ir_query_core::query::Request, super::super::issue::OperationFailure>
{
    let scope = text("task:query")?;
    let request = neural_stream_memory_ir_query_core::query::Request {
        repository_identity: identity(1),
        epoch: epoch(2),
        principal_identity: identity(3),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: identity(4),
            principal_identity: identity(3),
            can_read: true,
            allowed_scopes: vec![scope.clone()],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            allowed_fields: fields(),
            observed_at: 100,
            valid_until: 200,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: identity(5),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(50),
                until: Some(250),
            },
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            fields: fields(),
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 2,
            total_items: 8,
        },
        policy_identity: identity(40),
        continuation: None,
        current_time: Some(110),
    };
    debug_assert!(request.authority.can_read);
    debug_assert_eq!(request.policy_identity, policy().identity);
    Ok(request)
}

pub(super) fn fields() -> Vec<neural_stream_memory_ir_query_core::query::Field> {
    vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Metadata,
    ]
}

pub(super) fn proposal(
    scope: &str,
    sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
) -> Result<
    neural_stream_memory_ir_query_core::query::RecallProposal,
    super::super::issue::OperationFailure,
> {
    Ok(neural_stream_memory_ir_query_core::query::RecallProposal {
        scope: text(scope)?,
        sensitivity_ceiling: sensitivity,
        fields: fields(),
    })
}

pub(super) fn record(
    name: &str,
    content_byte: u8,
) -> Result<neural_stream_memory_ir_query_core::query::Record, super::super::issue::OperationFailure>
{
    Ok(neural_stream_memory_ir_query_core::query::Record {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_| super::super::issue::OperationFailure::Fixture)?,
        content_identity: identity(content_byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: text("task:query")?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(75),
            until: Some(225),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        available_fields: fields(),
    })
}

pub(super) fn records() -> Result<
    Vec<neural_stream_memory_ir_query_core::query::Record>,
    super::super::issue::OperationFailure,
> {
    Ok(vec![
        record("episode-c", 30)?,
        record("episode-a", 10)?,
        record("episode-b", 20)?,
    ])
}

pub(super) fn continuation(
    request: &neural_stream_memory_ir_query_core::query::Request,
) -> Result<
    neural_stream_memory_ir_query_core::query::Continuation,
    super::super::issue::OperationFailure,
> {
    Ok(neural_stream_memory_ir_query_core::query::Continuation {
        identity: identity(70),
        epoch: request.epoch,
        policy_identity: request.policy_identity,
        filters_identity: request.filters.identity,
        ordering_identity: policy().ordering_identity,
        last_content_identity: identity(10),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("episode-a")
            .map_err(|_| super::super::issue::OperationFailure::Fixture)?,
    })
}
