//! Explicit read authority shared by all frozen benchmark arms.

fn identity(label: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(label).as_bytes(),
    )
}

pub fn scope() -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str>
{
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "synthetic benchmark cohort",
        super::host::SCOPE_LABEL,
    )
    .map_err(|_| "synthetic scope invalid")
}

pub fn policy(config: &super::host::Config) -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: config.query_policy_identity,
        ordering_identity: identity(b"neural-stream.summary-zoom.query-order.v1"),
        max_families: 2,
        max_statuses: 2,
        max_fields: 5,
        max_authority_scopes: 1,
        max_page_items: 32,
        max_total_items: 32,
        max_scan_items: 32,
    }
}

pub fn selection(
    config: &super::host::Config,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    effective_minute: i64,
    is_node: bool,
) -> Result<super::super::SourceSelection, &'static str> {
    validate_selection(config, effective_minute)?;
    Ok(super::super::SourceSelection {
        request: request(config, epoch, effective_minute, is_node),
        policy: policy(config),
    })
}

fn validate_selection(
    config: &super::host::Config,
    effective_minute: i64,
) -> Result<(), &'static str> {
    let is_regular_minute = config.current_minute == 60;
    let is_control_minute = config.temporal_control && matches!(config.current_minute, 6 | 14);
    if !(0..120).contains(&effective_minute) {
        return Err("synthetic query authority changed");
    }
    if !is_regular_minute && !is_control_minute {
        return Err("synthetic query authority changed");
    }
    if config.principal_identity != super::host::principal() {
        return Err("synthetic query authority changed");
    }
    if config.scope != scope()? {
        return Err("synthetic query authority changed");
    }
    Ok(())
}

pub(super) fn request(
    config: &super::host::Config,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    effective_minute: i64,
    is_node: bool,
) -> neural_stream_memory_ir_query_core::query::Request {
    let fields = read_fields();
    neural_stream_memory_ir_query_core::query::Request {
        repository_identity: config.repository_identity,
        epoch,
        principal_identity: config.principal_identity,
        authority: read_authority(config, fields.clone()),
        filters: read_filters(config, effective_minute, is_node, fields),
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 32,
            total_items: 32,
        },
        policy_identity: config.query_policy_identity,
        continuation: None,
        current_time: Some(config.current_minute),
    }
}

pub(super) fn read_fields() -> Vec<neural_stream_memory_ir_query_core::query::Field> {
    vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Metadata,
        neural_stream_memory_ir_query_core::query::Field::Content,
        neural_stream_memory_ir_query_core::query::Field::Provenance,
    ]
}

fn read_authority(
    config: &super::host::Config,
    fields: Vec<neural_stream_memory_ir_query_core::query::Field>,
) -> neural_stream_memory_ir_query_core::query::AuthorityFacts {
    neural_stream_memory_ir_query_core::query::AuthorityFacts {
        decision_identity: config.query_authority_identity,
        principal_identity: config.principal_identity,
        can_read: true,
        allowed_scopes: vec![config.scope.clone()],
        sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        allowed_fields: fields,
        observed_at: 0,
        valid_until: 120,
    }
}

fn read_filters(
    config: &super::host::Config,
    effective_minute: i64,
    is_node: bool,
    fields: Vec<neural_stream_memory_ir_query_core::query::Field>,
) -> neural_stream_memory_ir_query_core::query::Filters {
    let (family, status) = selection_kind(is_node);
    neural_stream_memory_ir_query_core::query::Filters {
        identity: filter_identity(effective_minute, is_node),
        families: vec![family],
        scope: config.scope.clone(),
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(effective_minute),
            until: effective_minute.checked_add(1),
        },
        statuses: vec![status],
        sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        fields,
    }
}

const fn selection_kind(
    is_node: bool,
) -> (
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    neural_stream_memory_ir_contracts_core::ArtifactStatus,
) {
    let family = if is_node {
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
    } else {
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode
    };
    let status = if is_node {
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
    } else {
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
    };
    (family, status)
}

fn filter_identity(
    effective_minute: i64,
    is_node: bool,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    // Epoch is independently bound by Query::Request/Binding; the same
    // family/time filter identity remains valid when a parent inspection
    // resolves one admitted child at its earlier node epoch.
    let mut filter = blake3::Hasher::new();
    filter.update(b"neural-stream.synthetic-query-filter.v1\n");
    filter.update(&effective_minute.to_le_bytes());
    filter.update(&[u8::from(is_node)]);
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *filter.finalize().as_bytes(),
    )
}
