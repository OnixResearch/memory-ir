//! Caller-owned public synthetic grant checks, with no fallback approval.

pub(super) fn validate_config(config: &super::Config) -> Result<(), super::Error> {
    let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "synthetic benchmark cohort",
        super::SCOPE_LABEL,
    )
    .map_err(|_| super::Error::Invalid("synthetic scope"))?;
    let is_valid = has_valid_config_identity(config, &scope)
        && has_valid_config_clock(config)
        && has_valid_publication_grant(config);
    if !is_valid {
        return Err(super::Error::Invalid("synthetic public cohort contract"));
    }
    Ok(())
}

pub(super) fn has_valid_config_identity(
    config: &super::Config,
    scope: &neural_stream_memory_ir_contracts_core::contracts::DomainText,
) -> bool {
    config.principal_identity == super::principal()
        && config.scope == *scope
        && config.initial_epoch.parent().is_none()
        && config
            .initial_epoch
            .identity()
            .content_identity()
            .digest_bytes()
            != [0; 32]
        && config.initial_epoch.artifact_set_identity().digest_bytes() != [0; 32]
        && config.initial_epoch.graph_identity().digest_bytes() != [0; 32]
        && config.initial_epoch.status_set_identity().digest_bytes() != [0; 32]
        && config.repository_identity.digest_bytes() != [0; 32]
        && config.query_policy_identity.digest_bytes() != [0; 32]
        && config.query_authority_identity.digest_bytes() != [0; 32]
        && config.recorded_policy_identity.digest_bytes() != [0; 32]
        && config.current_policy_identity.digest_bytes() != [0; 32]
}

pub(super) fn has_valid_config_clock(config: &super::Config) -> bool {
    (config.current_minute == super::CURRENT_MINUTE || super::Repository::temporal_capable(config))
        && (!config.temporal_control || super::Repository::temporal_capable(config))
        && config.initial_recorded_minute >= 0
        && config.initial_recorded_minute < config.current_minute
}

pub(super) fn has_valid_publication_grant(config: &super::Config) -> bool {
    let grant = &config.publication_authority;
    grant.decision_identity.digest_bytes() != [0; 32]
        && grant.can_commit
        && grant.can_publish
        && grant.observed_at >= 0
        && grant.observed_at <= config.current_minute
        && grant.valid_until == super::GRANT_UNTIL_MINUTE
}

pub(super) fn validate_facts(
    config: &super::Config,
    facts: &neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    record: &neural_stream_memory_ir_query_core::query::Record,
    is_current: bool,
) -> Result<(), super::Error> {
    let expected_policy = if is_current {
        config.current_policy_identity
    } else {
        config.recorded_policy_identity
    };
    let expected_status = expected_status(record);
    let is_valid = has_valid_fact_identity(config, facts, record, expected_policy)
        && has_valid_fact_permissions(facts)
        && has_valid_fact_lifetime(config, facts, record, expected_status);
    if !is_valid {
        return Err(super::Error::Invalid(
            "unreviewed synthetic source-use grant",
        ));
    }
    Ok(())
}

pub(super) fn expected_status(
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> neural_stream_memory_ir_contracts_core::ArtifactStatus {
    if record.family == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode {
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
    } else {
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
    }
}

pub(super) fn has_valid_fact_identity(
    config: &super::Config,
    facts: &neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    record: &neural_stream_memory_ir_query_core::query::Record,
    expected_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> bool {
    facts.content == record.content_identity
        && facts.principal == config.principal_identity
        && facts.policy == expected_policy
        && facts.authority == config.query_authority_identity
        && facts.authorized
        && facts.sensitivity == neural_stream_memory_ir_contracts_core::Sensitivity::Public
        && facts.scopes.as_slice() == std::slice::from_ref(&config.scope)
}

pub(super) fn has_valid_fact_permissions(
    facts: &neural_stream_memory_ir_core::summary_zoom::admission::Facts,
) -> bool {
    facts.derive_use == neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed
        && facts.derive_purpose
            == neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed
        && facts.expose_use
            == neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed
        && facts.expose_purpose
            == neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed
        && facts.retention
            == neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained
}

pub(super) fn has_valid_fact_lifetime(
    config: &super::Config,
    facts: &neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    record: &neural_stream_memory_ir_query_core::query::Record,
    expected_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
) -> bool {
    facts.valid_time == record.valid_time
        && facts.status == expected_status
        && facts.dependencies_valid
        && facts.observed_at >= 0
        && facts.observed_at <= config.current_minute
        && facts.authority_until == super::GRANT_UNTIL_MINUTE
}

pub(super) fn has_valid_source_metadata(config: &super::Config, source: &super::Source) -> bool {
    let record = &source.record;
    !source.bytes.is_empty()
        && u64::try_from(source.bytes.len()).is_ok_and(|length| {
            length <= neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES
        })
        && record.content_identity == super::super::super::lineage::codec::digest(&source.bytes)
        && record.family
            == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode
        && record.scope == config.scope
        && record.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
        && record.sensitivity == neural_stream_memory_ir_contracts_core::Sensitivity::Public
        && has_required_source_fields(record)
        && record.valid_time.from.is_some()
}

pub(super) fn has_required_source_fields(
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> bool {
    record.available_fields.len() == 5
        && [
            neural_stream_memory_ir_query_core::query::Field::Identity,
            neural_stream_memory_ir_query_core::query::Field::Metadata,
            neural_stream_memory_ir_query_core::query::Field::Content,
            neural_stream_memory_ir_query_core::query::Field::Provenance,
            neural_stream_memory_ir_query_core::query::Field::Authority,
        ]
        .iter()
        .all(|field| record.available_fields.contains(field))
}

pub(super) fn validate_source(
    config: &super::Config,
    source: &super::Source,
    recorded_cutoff: i64,
) -> Result<(), super::Error> {
    if !has_valid_source_metadata(config, source) {
        return Err(super::Error::Invalid(
            "synthetic source content or metadata",
        ));
    }
    validate_facts(config, &source.recorded, &source.record, false)?;
    validate_facts(config, &source.current, &source.record, true)?;
    let is_temporally_valid = source.recorded.recorded_at <= recorded_cutoff
        && source.recorded.observed_at <= recorded_cutoff
        && source.current.observed_at >= recorded_cutoff;
    if !is_temporally_valid {
        return Err(super::Error::Invalid("synthetic source temporal grant"));
    }
    Ok(())
}

pub(super) struct NodeAdmission<'a> {
    pub(super) state: &'a neural_stream_memory_ir_store_core::store::RepositoryState,
    pub(super) sources: &'a [super::SourceEntry],
    pub(super) nodes: &'a [super::NodeEntry],
    pub(super) parent_recorded_minute: i64,
    pub(super) rights: &'a super::NodeRights,
}

pub(super) fn has_valid_reservation(input: &NodeAdmission<'_>) -> bool {
    let rights = input.rights;
    rights.parent_epoch == input.state.active_epoch.identity()
        && rights.next_epoch != rights.parent_epoch
        && rights.next_epoch.content_identity().digest_bytes() != [0; 32]
        && rights.next_recorded_minute >= input.parent_recorded_minute
        && rights.draft_content.digest_bytes() != [0; 32]
        && input.nodes.len() < 64
        && input
            .sources
            .iter()
            .all(|item| item.record.artifact_id != rights.artifact)
        && input
            .nodes
            .iter()
            .all(|item| item.record.artifact_id != rights.artifact)
}

pub(super) fn node_record(
    config: &super::Config,
    rights: &super::NodeRights,
) -> neural_stream_memory_ir_query_core::query::Record {
    neural_stream_memory_ir_query_core::query::Record {
        artifact_id: rights.artifact.clone(),
        content_identity: rights.draft_content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
        scope: config.scope.clone(),
        valid_time: rights.prospective_recorded.valid_time,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        available_fields: vec![
            neural_stream_memory_ir_query_core::query::Field::Identity,
            neural_stream_memory_ir_query_core::query::Field::Metadata,
            neural_stream_memory_ir_query_core::query::Field::Content,
            neural_stream_memory_ir_query_core::query::Field::Provenance,
            neural_stream_memory_ir_query_core::query::Field::Authority,
        ],
    }
}

pub(super) fn validate_node(
    config: &super::Config,
    input: NodeAdmission<'_>,
) -> Result<(), super::Error> {
    let is_valid_reservation =
        has_valid_reservation(&input) && input.rights.next_recorded_minute == config.current_minute;
    if !is_valid_reservation {
        return Err(super::Error::Invalid("synthetic node reservation"));
    }
    let record = node_record(config, input.rights);
    validate_node_facts(config, input.rights, &record)?;
    if !has_valid_node_clock(&input) {
        return Err(super::Error::Invalid(
            "synthetic node recorded/prospective clock",
        ));
    }
    Ok(())
}

pub(super) fn validate_node_facts(
    config: &super::Config,
    rights: &super::NodeRights,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> Result<(), super::Error> {
    for (facts, current) in [
        (&rights.prospective_recorded, false),
        (&rights.prospective_current, true),
        (&rights.published_recorded, false),
        (&rights.published_current, true),
    ] {
        validate_facts(config, facts, record, current)?;
    }
    Ok(())
}

pub(super) fn has_valid_node_clock(input: &NodeAdmission<'_>) -> bool {
    let rights = input.rights;
    rights.prospective_recorded.recorded_at <= input.parent_recorded_minute
        && rights.prospective_recorded.observed_at <= input.parent_recorded_minute
        && rights.published_recorded.recorded_at == rights.next_recorded_minute
        && rights.published_recorded.observed_at <= rights.next_recorded_minute
        && rights.prospective_recorded.valid_time == rights.published_recorded.valid_time
        && rights.prospective_current.valid_time == rights.published_current.valid_time
}

pub(super) fn valid_read(
    config: &super::Config,
    facts: &neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> bool {
    validate_facts(config, facts, record, true).is_ok()
        && facts.recorded_at <= config.current_minute
        && facts
            .record_until
            .is_none_or(|until| config.current_minute < until)
}
