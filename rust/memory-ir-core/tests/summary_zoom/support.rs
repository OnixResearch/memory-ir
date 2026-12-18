pub type Fixture<T> = Result<T, &'static str>;
pub type TestResult = Fixture<()>;

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(byte))
}

pub fn scope() -> Fixture<neural_stream_memory_ir_contracts_core::contracts::DomainText> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", "task:zoom")
        .map_err(|_| "fixture scope")
}

pub const fn time() -> neural_stream_memory_ir_contracts_core::ValidTime {
    neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(10),
        until: Some(80),
    }
}

pub fn record(name: &str, byte: u8) -> Fixture<neural_stream_memory_ir_query_core::query::Record> {
    Ok(neural_stream_memory_ir_query_core::query::Record {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_| "fixture artifact")?,
        content_identity: id(byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: scope()?,
        valid_time: time(),
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        available_fields: vec![
            neural_stream_memory_ir_query_core::query::Field::Identity,
            neural_stream_memory_ir_query_core::query::Field::Metadata,
        ],
    })
}

pub fn records() -> Fixture<Vec<neural_stream_memory_ir_query_core::query::Record>> {
    Ok(vec![record("source-b", 12)?, record("source-a", 11)?])
}

pub const fn query_policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: id(40),
        ordering_identity: id(41),
        max_families: 2,
        max_statuses: 2,
        max_fields: 2,
        max_authority_scopes: 2,
        max_page_items: 2,
        max_total_items: 2,
        max_scan_items: 2,
    }
}

pub const fn image_policy() -> neural_stream_memory_ir_image_core::image::Policy {
    neural_stream_memory_ir_image_core::image::Policy {
        identity: id(42),
        ordering_identity: id(43),
        max_candidates: 2,
        max_authority_scopes: 2,
        max_dependencies: 2,
        max_provenance: 2,
        minimum_relevance_ppm: 0,
        derive_views: false,
    }
}

fn query_request() -> Fixture<neural_stream_memory_ir_query_core::query::Request> {
    Ok(neural_stream_memory_ir_query_core::query::Request {
        repository_identity: id(1),
        epoch: epoch(2),
        principal_identity: id(3),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: id(4),
            principal_identity: id(3),
            can_read: true,
            allowed_scopes: vec![scope()?],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            allowed_fields: vec![
                neural_stream_memory_ir_query_core::query::Field::Identity,
                neural_stream_memory_ir_query_core::query::Field::Metadata,
            ],
            observed_at: 40,
            valid_until: 60,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: id(5),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope: scope()?,
            valid_time: time(),
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            fields: vec![
                neural_stream_memory_ir_query_core::query::Field::Identity,
                neural_stream_memory_ir_query_core::query::Field::Metadata,
            ],
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 2,
            total_items: 2,
        },
        policy_identity: id(40),
        continuation: None,
        current_time: Some(50),
    })
}

fn image_request(
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> Fixture<neural_stream_memory_ir_image_core::image::Request> {
    Ok(neural_stream_memory_ir_image_core::image::Request {
        task: neural_stream_memory_ir_image_core::image::TaskState {
            task_identity: id(6),
            state_identity: id(7),
            scope: scope()?,
            progress: vec![],
        },
        principal_identity: id(3),
        authority: neural_stream_memory_ir_image_core::image::AuthorityFacts {
            decision_identity: id(8),
            principal_identity: id(3),
            can_link: true,
            allowed_scopes: vec![scope()?],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            observed_at: 40,
            valid_until: 60,
        },
        current_time: Some(50),
        candidates: records
            .iter()
            .map(
                |record| neural_stream_memory_ir_image_core::image::Candidate {
                    artifact_id: record.artifact_id.clone(),
                    content_identity: record.content_identity,
                    family: record.family,
                    scope: record.scope.clone(),
                    valid_time: record.valid_time,
                    status: record.status,
                    sensitivity: record.sensitivity,
                    conflict: if record.artifact_id.as_str() == "source-b" {
                        neural_stream_memory_ir_image_core::image::ConflictState::Unresolved
                    } else {
                        neural_stream_memory_ir_image_core::image::ConflictState::None
                    },
                    use_authorized: true,
                    use_class: neural_stream_memory_ir_image_core::image::Use::Experience,
                    topic_identity: id(24),
                    relevance_ppm: 500,
                    context_tokens: 25,
                    dependencies: vec![],
                    provenance: vec![id(30)],
                },
            )
            .collect(),
        budget: neural_stream_memory_ir_image_core::image::Budget {
            artifact_items: 2,
            context_tokens: 50,
            belief_items: 1,
            experience_items: 2,
            progress_items: 1,
        },
        policy_identity: id(42),
    })
}

pub fn request() -> Fixture<neural_stream_memory_ir_core::summary_zoom::Request> {
    let mut records = records()?;
    records.reverse();
    Ok(neural_stream_memory_ir_core::summary_zoom::Request {
        epoch: Some(epoch(2)),
        query: query_request()?,
        query_policy: query_policy(),
        as_of_record_time: 45,
        image: image_request(&records)?,
        image_policy: image_policy(),
    })
}
