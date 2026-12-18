use super::*;

pub(crate) fn probe(root: &Path, case: &Case) -> Result<(), String> {
    let config = super::super::authority::config(case, "E0").map_err(str::to_string)?;
    if !Repository::temporal_capable(&config) {
        return Err("v1.2 temporal host capability unavailable".to_string());
    }
    let sources = source_roster(case, &config)?;
    let mut host = Repository::new(
        root.join("temporal-host-preflight"),
        config.clone(),
        sources,
        None,
    )
    .map_err(|error| format!("E0 private snapshot preflight failed: {error:?}"))?;
    let e0 = verify_e0_preflight(&mut host, case, &config)?;
    verify_source_transition(root, case, &config, e0)
}

fn verify_e0_preflight(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
) -> Result<neural_stream_memory_ir_store_core::store::EpochIdentity, String> {
    let early = case.stale_at_e0()?;
    let e0 = super::super::authority::source_epoch(case, "E0");
    let (source, plan, page, eligible) = read_e0_sources(host, &early, config, e0)?;
    let draft = super::super::authority::label(case, "pre-model-temporal-capability");
    let (candidate, artifact_ids) = super::super::tree::candidate(
        host,
        super::super::tree::CandidateInput {
            config,
            case: &early,
            source: &source,
            plan: &plan,
            page: &page,
            eligible: &eligible,
            span: super::super::tree::NodeSpan::predecessor_pair(),
            draft,
        },
    )
    .map_err(str::to_string)?;
    let expected = [&eligible[2].id, &eligible[3].id];
    if !predecessor_bound(&candidate, &artifact_ids, expected, e0) {
        return Err("E0 predecessor binding unavailable".to_string());
    }
    reserve_predecessor(PredecessorBinding {
        host,
        case,
        config,
        source: &source,
        page: &page,
        artifact_ids: &artifact_ids,
        e0,
        draft,
    })?;
    Ok(e0)
}

type E0Sources<'a> = (
    crate::summary_zoom::SourceSelection,
    neural_stream_memory_ir_query_core::query::Plan,
    neural_stream_memory_ir_query_core::query::Page,
    Vec<&'a super::super::cases::Source>,
);

fn read_e0_sources<'a>(
    host: &mut Repository,
    early: &'a Case,
    config: &super::super::host::Config,
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<E0Sources<'a>, String> {
    let (source, plan, page) =
        super::super::tree::source_page(host, early, config, e0).map_err(str::to_string)?;
    let eligible = early.eligible();
    if eligible.len() != 4 {
        return Err("E0 source snapshot is incomplete".to_string());
    }
    Ok((source, plan, page, eligible))
}

fn predecessor_bound(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    artifact_ids: &[String],
    expected: [&String; 2],
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> bool {
    if candidate.epoch != e0 {
        return false;
    }
    if candidate.leaves.len() != expected.len() {
        return false;
    }
    if artifact_ids.len() != expected.len() {
        return false;
    }
    artifact_ids.iter().all(|id| expected.contains(&id))
}

struct PredecessorBinding<'a> {
    host: &'a mut Repository,
    case: &'a Case,
    config: &'a super::super::host::Config,
    source: &'a crate::summary_zoom::SourceSelection,
    page: &'a neural_stream_memory_ir_query_core::query::Page,
    artifact_ids: &'a [String],
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
    draft: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

fn reserve_predecessor(mut binding: PredecessorBinding<'_>) -> Result<(), String> {
    let node = reserve_preflight_node(&mut binding)?;
    check_predecessor_use(&mut binding, &node)?;
    binding
        .host
        .abandon_reservation()
        .map_err(|_| "temporal preflight reservation not discarded".to_string())?;
    Ok(())
}

fn reserve_preflight_node(
    binding: &mut PredecessorBinding<'_>,
) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, String> {
    let node = neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!(
        "{}-preflight-node",
        binding.case.family_id
    ))
    .map_err(|_| "temporal node ID unavailable")?;
    let next = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::super::authority::label(binding.case, "preflight-E0-publication"),
    );
    binding
        .host
        .reserve_node(super::super::authority::node_rights(
            binding.config,
            node.clone(),
            binding.draft,
            super::super::authority::NodeTimeline {
                parent: binding.e0,
                parent_recorded_minute: 5,
                next,
                next_recorded_minute: 6,
            },
        ))
        .map_err(|_| "E0 prospective policy reservation unavailable")?;
    Ok(node)
}

fn check_predecessor_use(
    binding: &mut PredecessorBinding<'_>,
    node: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<(), String> {
    let records = crate::summary_zoom::lineage::source::select_bound_records(
        binding.page,
        binding.artifact_ids,
    )
    .map_err(|_| "E0 predecessor records are not authoritative")?;
    crate::summary_zoom::admission::check(
        binding.host,
        &binding.source.request,
        crate::summary_zoom::admission::EpochBinding {
            node: binding.e0,
            descendants: binding.e0,
            is_prospective_node: true,
        },
        crate::summary_zoom::admission::Target {
            artifact: node,
            content: binding.draft,
            is_node: true,
        },
        &records,
    )
    .map_err(|_| "E0 prospective source-use policy unavailable")?;
    Ok(())
}

fn verify_source_transition(
    root: &Path,
    case: &Case,
    config: &super::super::host::Config,
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), String> {
    // Separate model-free repository: prove the real source/graph transition
    // independently. It contains NO invented E0 candidate or admission.
    // The actual stale arm alone must generate and admit that E0 candidate.
    let mut transition_config = config.clone();
    transition_config.temporal_control = false;
    transition_config.current_minute = 60;
    let transition_sources = source_roster(case, &transition_config)?;
    let mut transitioned = Repository::new(
        root.join("temporal-source-transition-preflight"),
        transition_config.clone(),
        transition_sources,
        None,
    )
    .map_err(|error| format!("model-free source transition host unavailable: {error:?}"))?;
    let predecessor =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[2].id)
            .map_err(|_| "E0 predecessor ID malformed")?;
    let successor = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[4].id)
        .map_err(|_| "E1 successor ID malformed")?;
    let edge = Supersession {
        predecessor,
        successor,
    };
    publish_e1(&mut transitioned, case, &transition_config, e0, &edge)?;
    verify_e1_graph(&mut transitioned, case, &transition_config, edge)
}

struct Supersession {
    predecessor: neural_stream_memory_ir_contracts_core::ArtifactId,
    successor: neural_stream_memory_ir_contracts_core::ArtifactId,
}

fn publish_e1(
    transitioned: &mut Repository,
    case: &Case,
    transition_config: &super::super::host::Config,
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
    edge: &Supersession,
) -> Result<(), String> {
    transitioned
        .declare_supersedes(edge.successor.clone(), edge.predecessor.clone())
        .map_err(|_| "E1 graph declaration unavailable")?;
    let additions = case
        .sources
        .iter()
        .filter(|source| (4..=7).contains(&source.slot))
        .map(|source| {
            super::super::authority::source(transition_config, source).map_err(str::to_string)
        })
        .collect::<Result<Vec<_>, _>>()?;
    transitioned
        .advance_epoch(
            super::super::authority::e1_after_stale(case, e0),
            14,
            additions,
        )
        .map_err(|_| "E1 source/supersession publication unavailable")?;
    Ok(())
}

fn verify_e1_graph(
    transitioned: &mut Repository,
    case: &Case,
    transition_config: &super::super::host::Config,
    edge: Supersession,
) -> Result<(), String> {
    let e1 = super::super::authority::source_epoch(case, "E1");
    if transitioned.active_epoch() != e1 {
        return Err("E1 source transition was not read back active".to_string());
    }
    let (_, plan, page) =
        super::super::tree::source_page(transitioned, case, transition_config, e1)
            .map_err(str::to_string)?;
    if page.records.len() != 8 {
        return Err("E1 source transition dropped a source".to_string());
    }
    let graph = crate::summary_zoom::invalidation::GraphPort::read_graph(transitioned, &plan)
        .map_err(|_| "complete E1 supersession graph unavailable")?;
    if !graph_rejects_predecessor(&graph, case, e1, edge) {
        return Err("E1 graph did not reject superseded E0 source".to_string());
    }
    Ok(())
}

fn graph_rejects_predecessor(
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    case: &Case,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    edge: Supersession,
) -> bool {
    if !graph.edges.iter().any(|observed| {
        observed.source == edge.successor
            && observed.target == edge.predecessor
            && observed.relation == neural_stream_memory_ir_planner_core::RelationKind::Supersedes
    }) {
        return false;
    }
    neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
        graph,
        e1,
        &[
            neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
                artifact: edge.predecessor,
                content: super::super::authority::identity_bytes(&case.sources[2].bytes),
            },
        ],
    ) == Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
}
