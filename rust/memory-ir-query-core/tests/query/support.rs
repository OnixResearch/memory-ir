pub type TestResult = Result<(), &'static str>;

pub const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

pub fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_error| "text must validate")
}

pub const fn policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_families: 8,
        max_statuses: 8,
        max_fields: 8,
        max_authority_scopes: 4,
        max_page_items: 8,
        max_total_items: 32,
        max_scan_items: 64,
    }
}

pub fn request() -> Result<neural_stream_memory_ir_query_core::query::Request, &'static str> {
    let scope = text("task:alpha")?;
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
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(50),
                until: Some(250),
            },
            statuses: vec![
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            ],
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

pub fn recall_request() -> Result<neural_stream_memory_ir_query_core::query::Request, &'static str>
{
    let mut request = request()?;
    request.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode];
    Ok(request)
}

pub fn proposal(
    scope: &str,
    sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
) -> Result<neural_stream_memory_ir_query_core::query::RecallProposal, &'static str> {
    Ok(neural_stream_memory_ir_query_core::query::RecallProposal {
        scope: text(scope)?,
        sensitivity_ceiling: sensitivity,
        fields: fields(),
    })
}

pub fn fields() -> Vec<neural_stream_memory_ir_query_core::query::Field> {
    vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Metadata,
    ]
}

pub fn record(
    name: &str,
    content_byte: u8,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
) -> Result<neural_stream_memory_ir_query_core::query::Record, &'static str> {
    Ok(neural_stream_memory_ir_query_core::query::Record {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| "artifact id must validate")?,
        content_identity: identity(content_byte),
        family,
        scope: text("task:alpha")?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(75),
            until: Some(225),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity,
        available_fields: fields(),
    })
}

pub fn records() -> Result<Vec<neural_stream_memory_ir_query_core::query::Record>, &'static str> {
    Ok(vec![
        record(
            "episode-c",
            30,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        )?,
        record(
            "evidence-a",
            10,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        )?,
        record(
            "evidence-secret",
            15,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        )?,
        record(
            "episode-b",
            20,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        )?,
    ])
}

pub fn continuation(
    draft: neural_stream_memory_ir_query_core::query::ContinuationDraft,
) -> neural_stream_memory_ir_query_core::query::Continuation {
    neural_stream_memory_ir_query_core::query::Continuation {
        identity: identity(50),
        epoch: draft.epoch,
        policy_identity: draft.policy_identity,
        filters_identity: draft.filters_identity,
        ordering_identity: draft.ordering_identity,
        last_content_identity: draft.last_content_identity,
        last_artifact_id: draft.last_artifact_id,
    }
}
