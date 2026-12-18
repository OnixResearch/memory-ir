use neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort;

#[path = "retention/observed.rs"]
pub(crate) mod observed;

fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    super::super::super::support::id(byte)
}

pub(crate) fn inventory_facts(
    source: &neural_stream_memory_ir_query_core::query::Record,
) -> neural_stream_memory_ir_core::retention::Request {
    neural_stream_memory_ir_core::retention::Request {
        artifact_id: source.artifact_id.clone(),
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Episode,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        content_identity: source.content_identity,
        sensitivity: neural_stream_memory_ir_core::retention::SensitivityClass::Restricted,
        purpose: Some(neural_stream_memory_ir_core::retention::Purpose {
            label: "fixture-retention".to_string(),
        }),
        schedule: neural_stream_memory_ir_core::retention::Schedule {
            expires_at: Some(100),
        },
        current_time: Some(120),
        holds: Vec::new(),
        release: None,
        locations: vec![neural_stream_memory_ir_core::retention::LocationInventory {
            class: neural_stream_memory_ir_core::retention::LocationClass::Primary,
            location_identity: id(150),
            content_identity: source.content_identity,
            observed: true,
        }],
        inventory_complete: true,
        required_copies: Vec::new(),
        dependents: Vec::new(),
        derivatives: Vec::new(),
        authority: Some(neural_stream_memory_ir_core::retention::AuthorityFacts {
            decision_identity: id(151),
            can_purge: true,
            can_release_hold: false,
            observed_at: 110,
            valid_until: 200,
        }),
        policy: neural_stream_memory_ir_core::retention::Policy {
            policy_identity: id(152),
            requires_redaction: false,
            withdraw_on_expiry: false,
            allows_unresolved_remediation: false,
            max_locations: 16,
            max_dependents: 16,
            max_derivatives: 16,
            max_holds: 4,
        },
        scope: neural_stream_memory_ir_core::retention::Scope::Whole,
        lineage_identity: None,
    }
}

fn dependent(
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    kind: neural_stream_memory_ir_contracts_core::ArtifactKind,
) -> neural_stream_memory_ir_core::retention::Dependent {
    neural_stream_memory_ir_core::retention::Dependent {
        artifact_id: artifact.clone(),
        kind,
        state: neural_stream_memory_ir_core::retention::DependentState::Invalidated,
    }
}

type Fixture = super::super::fixture::TestResult<()>;

fn add_cached_projection(
    host: &mut super::super::super::ingestion_support::TestHost,
    candidate: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> super::super::fixture::TestResult<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let cache = neural_stream_memory_ir_contracts_core::ArtifactId::parse("cached-projection")
        .map_err(|_| "cache artifact")?;
    let content = id(153);
    let mut versions = super::invalidation::graph_versions(host);
    assert!(versions.iter().all(|version| version.artifact != cache));
    assert!(
        host.graph_witnesses
            .iter()
            .all(|witness| witness.dependent != cache)
    );
    versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: cache.clone(),
            content,
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Cache,
        },
    );
    host.graph_versions = Some(versions);
    host.graph_lineages.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: candidate.clone(),
            dependent: cache.clone(),
        },
    );
    host.graph_witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: cache,
            children: vec![candidate.clone()],
        },
    );
    Ok(content)
}

pub(crate) fn prepare(
    host: &mut super::super::super::ingestion_support::TestHost,
    node: &neural_stream_memory_ir_query_core::query::Request,
    policy_query: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    facts: neural_stream_memory_ir_core::retention::Request,
) -> super::super::fixture::TestResult<neural_stream_memory_ir_core::retention::Request> {
    assert_eq!(facts.artifact_id, host.source_records[0].artifact_id);
    assert_ne!(
        facts.content_identity,
        host.source_records[1].content_identity
    );
    let manifest = host.canonical[0].1.manifest().to_vec();
    let content = host.canonical[0].1.content_identity();
    let query_plan = neural_stream_memory_ir_query_core::query::plan(node.clone(), policy_query)
        .map_err(|_| "node query plan")?;
    let source = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: facts.artifact_id.clone(),
        content: facts.content_identity,
    };
    neural_stream_memory_ir_shell::summary_zoom::retention::prepare(
        host,
        &query_plan,
        &source,
        &[
            neural_stream_memory_ir_shell::summary_zoom::retention::ManifestObservation {
                artifact,
                content,
                bytes: &manifest,
            },
        ],
        facts,
    )
    .map_err(|_| "verified derivative inventory")
}

fn prepare_direct(
    host: &mut super::super::super::ingestion_support::TestHost,
    node: &neural_stream_memory_ir_query_core::query::Request,
    policy_query: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    source: &neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource,
    facts: neural_stream_memory_ir_core::retention::Request,
) -> Result<
    neural_stream_memory_ir_core::retention::Request,
    neural_stream_memory_ir_shell::summary_zoom::retention::Error,
> {
    let query_plan = neural_stream_memory_ir_query_core::query::plan(node.clone(), policy_query)
        .map_err(|_| neural_stream_memory_ir_shell::summary_zoom::retention::Error::Unavailable)?;
    let manifest = host.canonical[0].1.manifest().to_vec();
    let content = host.canonical[0].1.content_identity();
    neural_stream_memory_ir_shell::summary_zoom::retention::prepare(
        host,
        &query_plan,
        source,
        &[
            neural_stream_memory_ir_shell::summary_zoom::retention::ManifestObservation {
                artifact,
                content,
                bytes: &manifest,
            },
        ],
        facts,
    )
}

pub(super) fn observe_current(
    host: &mut super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    state: neural_stream_memory_ir_core::summary_zoom::admission::Retention,
) -> Fixture {
    let record = host
        .source_records
        .iter()
        .find(|record| record.artifact_id == *artifact)
        .ok_or("source record")?;
    let content = record.content_identity;
    let mut facts = host
        .observe(
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact,
                content,
                is_node: false,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
            source.principal_identity,
        )
        .map_err(|_| "fresh current observation")?;
    assert_eq!(facts.content, content);
    assert_eq!(facts.principal, source.principal_identity);
    facts.retention = state;
    host.admission_overrides.push((
        artifact.as_str().to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        facts,
    ));
    Ok(())
}

// r[verify summary_zoom.retention.cache_eviction_is_mistaken_for_purge]
#[test]
fn cache_eviction_keeps_source_and_summary_available() -> Fixture {
    let (mut host, node, source, query_policy, artifact) = super::published()?;
    let record = host.source_records[0].clone();
    let cached_summary = host.canonical[0].1.content_identity();
    let mut facts = inventory_facts(&record);
    facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
    facts
        .locations
        .push(neural_stream_memory_ir_core::retention::LocationInventory {
            class: neural_stream_memory_ir_core::retention::LocationClass::Cache,
            location_identity: id(154),
            content_identity: cached_summary,
            observed: true,
        });
    let prepared = prepare(&mut host, &node, query_policy, &artifact, facts)?;
    let mut store = observed::LocationStore::new(&prepared);
    let outcome =
        neural_stream_memory_ir_shell::retention::execute(&mut store, observed::request(prepared))
            .map_err(|_| "observed cache eviction")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("cache eviction receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::CacheEvicted
    );
    assert!(receipt.cache_evicted);
    assert!(receipt.deletion_complete);
    assert!(!receipt.payload_deleted);
    assert_eq!(store.copies.len(), 1);
    assert_eq!(
        store.copies[0].class,
        neural_stream_memory_ir_core::retention::LocationClass::Primary
    );
    let page = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::request(node, source, query_policy, &artifact, None),
    )
    .map_err(|_| "cache eviction read audit")?;
    assert!(matches!(
        page,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { .. }
    ));
    Ok(())
}

// r[verify summary_zoom.retention.source_is_redacted_after_summarization]
#[test]
fn redacted_current_source_closes_prior_candidate_and_cache_without_sibling() -> Fixture {
    let (mut host, node, source, query_policy, artifact) = super::published()?;
    let cached = add_cached_projection(&mut host, &artifact)?;
    let record = host.source_records[0].clone();
    let mut facts = inventory_facts(&record);
    facts.sensitivity = neural_stream_memory_ir_core::retention::SensitivityClass::SecretDetected {
        detector: id(155),
    };
    facts.policy.requires_redaction = true;
    facts.dependents = vec![
        dependent(
            &artifact,
            neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
        ),
        dependent(
            &neural_stream_memory_ir_contracts_core::ArtifactId::parse("cached-projection")
                .map_err(|_| "cache artifact")?,
            neural_stream_memory_ir_contracts_core::ArtifactKind::ActivationImage,
        ),
    ];
    let facts = prepare(&mut host, &node, query_policy, &artifact, facts)?;
    assert!(facts.required_copies.contains(&cached));
    assert_eq!(facts.required_copies.len(), 4);
    assert!(
        !facts
            .required_copies
            .contains(&host.source_records[1].content_identity)
    );
    let neural_stream_memory_ir_core::retention::Decision::Redact(projection) =
        neural_stream_memory_ir_core::retention::decide(&facts)
            .map_err(|_| "redaction policy decision")?
    else {
        return Err("redaction plan");
    };
    assert_eq!(projection.source_content_identity, record.content_identity);
    assert!(projection.requires_admission);
    assert!(projection.information_loss);
    observe_current(
        &mut host,
        &source,
        &record.artifact_id,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Redacted,
    )?;
    let before = host.source_reads;
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::request(node, source, query_policy, &artifact, None),
    )
    .map_err(|_| "redacted zoom audit")?;
    assert_eq!(
        response,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before);
    Ok(())
}

// A whole-scope plan cannot omit the dependent candidate from its inventory.
#[test]
fn whole_scope_rejects_a_missing_dependent_inventory_entry() -> Fixture {
    let (mut host, node, _, query_policy, artifact) = super::published()?;
    let record = host.source_records[0].clone();
    let source = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: record.artifact_id.clone(),
        content: record.content_identity,
    };
    let facts = inventory_facts(&record);
    assert!(matches!(
        prepare_direct(&mut host, &node, query_policy, &artifact, &source, facts),
        Err(neural_stream_memory_ir_shell::summary_zoom::retention::Error::Unavailable)
    ));
    Ok(())
}

/// The host's own graph, served under an epoch other than the read plan's.
struct OtherEpochGraph<'a>(&'a mut super::super::super::ingestion_support::TestHost);

impl neural_stream_memory_ir_shell::summary_zoom::invalidation::GraphPort for OtherEpochGraph<'_> {
    fn read_graph(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        let mut graph =
            neural_stream_memory_ir_shell::summary_zoom::invalidation::GraphPort::read_graph(
                self.0, plan,
            )?;
        assert_eq!(graph.epoch, plan.epoch);
        graph.epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(250));
        Ok(graph)
    }
}

// Required copies are rebuilt from the graph at the read plan's own epoch:
// a graph observed at any other epoch is refused, never planned from.
#[test]
fn whole_scope_rejects_a_graph_from_another_epoch() -> Fixture {
    let (mut host, node, _, query_policy, artifact) = super::published()?;
    let record = host.source_records[0].clone();
    let source = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: record.artifact_id.clone(),
        content: record.content_identity,
    };
    let mut facts = inventory_facts(&record);
    facts.dependents = vec![dependent(
        &artifact,
        neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
    )];
    let query_plan = neural_stream_memory_ir_query_core::query::plan(node, query_policy)
        .map_err(|_| "node query plan")?;
    let manifest = host.canonical[0].1.manifest().to_vec();
    let observations = [
        neural_stream_memory_ir_shell::summary_zoom::retention::ManifestObservation {
            artifact: &artifact,
            content: host.canonical[0].1.content_identity(),
            bytes: &manifest,
        },
    ];
    let prepared = neural_stream_memory_ir_shell::summary_zoom::retention::prepare(
        &mut host,
        &query_plan,
        &source,
        &observations,
        facts.clone(),
    )
    .map_err(|_| "inventory at the read epoch")?;
    assert_eq!(prepared.required_copies.len(), 3);
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::retention::prepare(
            &mut OtherEpochGraph(&mut host),
            &query_plan,
            &source,
            &observations,
            facts,
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::retention::Error::Unavailable)
    ));
    Ok(())
}

// The request's source content and artifact must each match the bound source.
#[test]
fn whole_scope_rejects_independent_source_identity_mismatches() -> Fixture {
    for mismatch_content in [true, false] {
        let (mut host, node, _, query_policy, artifact) = super::published()?;
        let record = host.source_records[0].clone();
        let source = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
            artifact: record.artifact_id.clone(),
            content: record.content_identity,
        };
        let mut facts = inventory_facts(&record);
        facts.dependents = vec![dependent(
            &artifact,
            neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
        )];
        if mismatch_content {
            facts.content_identity = id(209);
        } else {
            facts.artifact_id =
                neural_stream_memory_ir_contracts_core::ArtifactId::parse("unrelated-source")
                    .map_err(|_| "unrelated source")?;
        }
        assert!(matches!(
            prepare_direct(&mut host, &node, query_policy, &artifact, &source, facts),
            Err(neural_stream_memory_ir_shell::summary_zoom::retention::Error::Unavailable)
        ));
    }
    Ok(())
}
