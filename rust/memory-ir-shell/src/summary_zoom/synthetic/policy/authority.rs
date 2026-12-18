//! Cohort-limited explicit public-synthetic grants and deterministic intents.

#[path = "authority/intent.rs"]
mod intent;
pub use intent::{AdmissionEpochs, admission_grant};

pub fn identity(label: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(label).as_bytes(),
    )
}

pub fn label(
    case: &super::cases::Case,
    suffix: &str,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    identity(format!("neural-stream.synthetic-zoom.{}:{}", case.id, suffix).as_bytes())
}

pub fn source_epoch(
    case: &super::cases::Case,
    which: &str,
) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(label(
        case,
        &format!("source-epoch-{which}"),
    ))
}

fn initial_epoch(
    case: &super::cases::Case,
    which: &str,
) -> neural_stream_memory_ir_store_core::store::Epoch {
    neural_stream_memory_ir_store_core::store::Epoch::bind(
        source_epoch(case, which),
        None,
        label(case, &format!("{which}-artifact-set")),
        label(case, &format!("{which}-graph")),
        label(case, &format!("{which}-status-set")),
    )
}

pub fn e1_after_stale(
    case: &super::cases::Case,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> neural_stream_memory_ir_store_core::store::Epoch {
    neural_stream_memory_ir_store_core::store::Epoch::bind(
        source_epoch(case, "E1"),
        Some(parent),
        label(case, "E1-artifact-set"),
        label(case, "E1-graph"),
        label(case, "E1-status-set"),
    )
}

pub fn config(
    case: &super::cases::Case,
    first_epoch: &str,
) -> Result<super::host::Config, &'static str> {
    let epoch = epoch_plan(case, first_epoch)?;
    let scope = super::query::scope()?;
    let query_authority_identity = label(case, "reviewed-public-synthetic-grant");
    Ok(reviewed_config(
        case,
        scope,
        epoch,
        query_authority_identity,
    ))
}

struct EpochPlan<'a> {
    name: &'a str,
    cutoff: i64,
    is_temporal_control: bool,
}

fn epoch_plan<'a>(case: &super::cases::Case, name: &'a str) -> Result<EpochPlan<'a>, &'static str> {
    let cutoff = if matches!(name, "E0") {
        5
    } else if matches!(name, "E1") {
        14
    } else {
        return Err("invalid synthetic source epoch");
    };
    Ok(EpochPlan {
        name,
        cutoff,
        is_temporal_control: temporal_control(case, name),
    })
}

fn temporal_control(case: &super::cases::Case, epoch: &str) -> bool {
    matches!(
        (
            case.control.as_deref(),
            epoch,
            case.epoch.as_str(),
            case.cutoff,
            case.effective_minute,
        ),
        (Some("stale_lineage"), "E0", "E1", 14, 15)
    )
}

fn reviewed_config(
    case: &super::cases::Case,
    scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    epoch: EpochPlan<'_>,
    query_authority_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> super::host::Config {
    super::host::Config {
        repository_identity: label(case, "private-ephemeral-repository"),
        principal_identity: super::host::principal(),
        scope,
        query_policy_identity: label(case, "reviewed-query-admission-policy"),
        query_authority_identity,
        recorded_policy_identity: label(case, "recorded-source-use-policy"),
        current_policy_identity: label(case, "current-source-use-policy"),
        publication_authority: publication_grant(query_authority_identity),
        initial_epoch: initial_epoch(case, epoch.name),
        initial_recorded_minute: epoch.cutoff,
        current_minute: if epoch.is_temporal_control { 6 } else { 60 },
        temporal_control: epoch.is_temporal_control,
    }
}

const fn publication_grant(
    decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity,
        can_commit: true,
        can_publish: true,
        can_rollback: false,
        observed_at: 0,
        valid_until: 120,
    }
}

#[derive(Clone, Copy)]
struct FactBasis {
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    recorded_at: i64,
    is_node: bool,
}

fn facts(
    config: &super::host::Config,
    basis: FactBasis,
    is_current: bool,
) -> neural_stream_memory_ir_core::summary_zoom::admission::Facts {
    neural_stream_memory_ir_core::summary_zoom::admission::Facts {
        content: basis.content,
        principal: config.principal_identity,
        authority: config.query_authority_identity,
        policy: if is_current {
            config.current_policy_identity
        } else {
            config.recorded_policy_identity
        },
        observed_at: if is_current {
            config.current_minute
        } else {
            basis.recorded_at
        },
        authority_until: 120,
        authorized: true,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        scopes: vec![config.scope.clone()],
        derive_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        derive_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        retention: neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
        valid_time: basis.valid_time,
        recorded_at: basis.recorded_at,
        record_until: None,
        status: if basis.is_node {
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
        } else {
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
        },
        dependencies_valid: true,
        conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
    }
}

pub fn source(
    config: &super::host::Config,
    source: &super::cases::Source,
) -> Result<super::host::Source, &'static str> {
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&source.id)
        .map_err(|_| "source artifact ID")?;
    let content = identity_bytes(&source.bytes);
    let basis = source_basis(source, content)?;
    let record = source_record(config, artifact, content, basis.valid_time);
    Ok(super::host::Source {
        record,
        bytes: source.bytes.clone(),
        recorded: facts(config, basis, false),
        current: facts(config, basis, true),
    })
}

fn source_basis(
    source: &super::cases::Source,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<FactBasis, &'static str> {
    if !(0..120).contains(&source.recorded_minute) || !(0..120).contains(&source.valid_minute) {
        return Err("source chronology outside synthetic authority");
    }
    let valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(source.valid_minute),
        until: Some(120),
    };
    Ok(FactBasis {
        content,
        valid_time,
        recorded_at: source.recorded_minute,
        is_node: false,
    })
}

fn source_record(
    config: &super::host::Config,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
) -> neural_stream_memory_ir_query_core::query::Record {
    neural_stream_memory_ir_query_core::query::Record {
        artifact_id: artifact,
        content_identity: content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: config.scope.clone(),
        valid_time,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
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

pub fn identity_bytes(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub struct NodeTimeline {
    pub parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub parent_recorded_minute: i64,
    pub next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub next_recorded_minute: i64,
}

pub fn node_rights(
    config: &super::host::Config,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    draft: neural_stream_memory_ir_contracts_core::ContentIdentity,
    timeline: NodeTimeline,
) -> super::host::NodeRights {
    assert!(timeline.parent_recorded_minute >= 0);
    assert!(timeline.parent_recorded_minute <= timeline.next_recorded_minute);
    assert!(timeline.next_recorded_minute <= 120);
    let valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(0),
        until: Some(120),
    };
    let prospective = FactBasis {
        content: draft,
        valid_time,
        recorded_at: timeline.parent_recorded_minute,
        is_node: true,
    };
    let published = FactBasis {
        recorded_at: timeline.next_recorded_minute,
        ..prospective
    };
    super::host::NodeRights {
        artifact,
        draft_content: draft,
        parent_epoch: timeline.parent,
        next_epoch: timeline.next,
        next_recorded_minute: timeline.next_recorded_minute,
        prospective_recorded: facts(config, prospective, false),
        prospective_current: facts(config, prospective, true),
        published_recorded: facts(config, published, false),
        published_current: facts(config, published, true),
    }
}
