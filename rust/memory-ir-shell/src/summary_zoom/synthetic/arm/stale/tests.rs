use super::*;

fn reviewed_case() -> Case {
    let frozen = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    super::super::super::cases::load(
        &frozen.join("COHORT.json"),
        &frozen.join("PREREGISTRATION_V2.md"),
        super::super::super::cases::Partition::Development,
    )
    .expect("frozen development roster")
    .into_iter()
    .find(|case| case.control.as_deref() == Some("stale_lineage"))
    .expect("reviewed stale control")
}

fn e1_graph(
    case: &Case,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    predecessor: &ArtifactId,
    artifact: &ArtifactId,
) -> neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
    let other = ArtifactId::parse(&case.sources[3].id).expect("E0 sibling");
    let successor = ArtifactId::parse(&case.sources[4].id).expect("E1 successor");
    let source = |slot: usize| neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
        artifact: ArtifactId::parse(&case.sources[slot].id).expect("frozen source identity"),
        content: super::super::super::authority::identity_bytes(&case.sources[slot].bytes),
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
    };
    neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
        epoch: e1,
        versions: vec![
            source(2),
            source(3),
            source(4),
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: artifact.clone(),
                content: super::super::super::authority::identity(b"reviewed E0 candidate"),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
                kind:
                    neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
            },
        ],
        edges: vec![neural_stream_memory_ir_planner_core::DependencyEdge {
            source: successor,
            target: predecessor.clone(),
            relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        }],
        lineages: vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: other.clone(),
                dependent: artifact.clone(),
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: predecessor.clone(),
                dependent: artifact.clone(),
            },
        ],
        witnesses: vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: artifact.clone(),
                children: vec![other, predecessor.clone()],
            },
        ],
        generated_lineages: Vec::new(),
        generated_witnesses: Vec::new(),
    }
}

#[test]
fn candidate_dependency_requires_typed_expiration_at_e1() {
    let case = reviewed_case();
    let e1 = super::super::super::authority::source_epoch(&case, "E1");
    let predecessor = ArtifactId::parse(&case.sources[2].id).expect("E0 predecessor");
    let artifact = ArtifactId::parse(format!("{}-r{}-s11-n0", case.family_id, case.row_index))
        .expect("published E0 candidate identity");
    let graph = e1_graph(&case, e1, &predecessor, &artifact);
    super::validation::require_expired_lineage(&case, &graph, e1, &artifact, &predecessor)
        .expect("complete canonical E0 source witness truly stale at E1");
    let mut wrong_epoch = graph.clone();
    wrong_epoch.epoch = super::super::super::authority::source_epoch(&case, "E0");
    assert!(
        super::validation::require_expired_lineage(
            &case,
            &wrong_epoch,
            e1,
            &artifact,
            &predecessor
        )
        .is_err(),
        "unrelated epoch graph failure cannot be logged as typed stale denial"
    );
    let mut missing_authority = graph;
    missing_authority.versions.pop();
    assert!(
        super::validation::require_expired_lineage(
            &case,
            &missing_authority,
            e1,
            &artifact,
            &predecessor
        )
        .is_err(),
        "unverified candidate graph cannot be relabeled a stale rejection"
    );
}
