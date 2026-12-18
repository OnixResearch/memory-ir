#[path = "invalidation/fixtures.rs"]
mod fixtures;
#[path = "invalidation/generated.rs"]
mod generated;

#[test]
fn validation_rejects_epoch_mismatch_and_zero_digest() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{validate, Error};

    let mut graph = fixtures::snapshot()?;
    assert_eq!(
        validate(&graph, super::support::epoch(3)),
        Err(Error::Epoch)
    );
    graph.epoch = super::support::epoch(0);
    assert_eq!(validate(&graph, graph.epoch), Err(Error::Epoch));
    Ok(())
}

#[test]
fn validation_rejects_empty_and_oversized_graph_channels() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{validate, Error};

    let mut at_node_limit = fixtures::snapshot()?;
    at_node_limit.versions.clear();
    at_node_limit.edges.clear();
    at_node_limit.lineages.clear();
    at_node_limit.witnesses.clear();
    for index in 0..4_096 {
        at_node_limit.versions.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: fixtures::artifact(&format!("node-limit-{index}"))?,
                content: super::support::id(7),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
            },
        );
    }
    assert_eq!(validate(&at_node_limit, at_node_limit.epoch), Ok(()));

    let mut graph = fixtures::snapshot()?;
    graph.versions.clear();
    graph.edges.clear();
    graph.lineages.clear();
    graph.witnesses.clear();
    assert_eq!(validate(&graph, graph.epoch), Err(Error::Graph));

    let mut over_node_limit = at_node_limit;
    over_node_limit.versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: fixtures::artifact("node-limit-extra")?,
            content: super::support::id(7),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
        },
    );
    assert_eq!(
        validate(&over_node_limit, over_node_limit.epoch),
        Err(Error::Graph)
    );

    let mut graph = fixtures::snapshot()?;
    let mut artifacts = Vec::new();
    for index in 0..65 {
        let artifact = fixtures::artifact(&format!("edge-node-{index}"))?;
        artifacts.push(artifact.clone());
        graph.versions.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact,
                content: super::support::id(7),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
            },
        );
    }
    let relations = [
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
        neural_stream_memory_ir_planner_core::RelationKind::Supports,
        neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
        neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
    ];
    'edges: for source in &artifacts {
        for target in &artifacts {
            if source == target {
                continue;
            }
            for relation in relations {
                for provenance in [
                    neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
                    neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred,
                ] {
                    graph
                        .edges
                        .push(neural_stream_memory_ir_planner_core::DependencyEdge {
                            source: source.clone(),
                            target: target.clone(),
                            relation,
                            provenance,
                        });
                    if graph.edges.len() + graph.lineages.len() + graph.generated_lineages.len()
                        == 16_385
                    {
                        break 'edges;
                    }
                }
            }
        }
    }
    assert_eq!(graph.edges.len(), 16_381);
    let over_edge_limit = graph.clone();
    graph.edges.pop();
    assert_eq!(validate(&graph, graph.epoch), Ok(()));
    assert_eq!(
        validate(&over_edge_limit, over_edge_limit.epoch),
        Err(Error::Graph)
    );

    // Generated lineages count toward the same 16_384-edge channel.
    let left = fixtures::artifact("left")?;
    let right = fixtures::artifact("right")?;
    let parent = fixtures::artifact("parent")?;
    let mut generated_over = over_edge_limit;
    generated_over.edges.truncate(16_379);
    generated_over.generated_lineages.extend([
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: left.clone(),
            dependent: parent.clone(),
        },
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: right.clone(),
            dependent: parent.clone(),
        },
    ]);
    generated_over.generated_witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: parent,
            children: vec![left, right],
        },
    );
    assert_eq!(
        validate(&generated_over, generated_over.epoch),
        Err(Error::Graph)
    );
    let mut generated_at_limit = generated_over;
    generated_at_limit.edges.pop();
    assert_eq!(
        validate(&generated_at_limit, generated_at_limit.epoch),
        Ok(())
    );

    let mut graph = fixtures::snapshot()?;
    let left = fixtures::artifact("left")?;
    let right = fixtures::artifact("right")?;
    for index in 0..2_046 {
        let candidate = fixtures::artifact(&format!("witness-candidate-{index}"))?;
        graph.versions.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: candidate.clone(),
                content: super::support::id(8),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
            },
        );
        graph.lineages.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: left.clone(),
                dependent: candidate.clone(),
            },
        );
        graph.witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: candidate.clone(),
                children: vec![left.clone()],
            },
        );
        graph.generated_lineages.extend([
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: left.clone(),
                dependent: candidate.clone(),
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: right.clone(),
                dependent: candidate.clone(),
            },
        ]);
        graph.generated_witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: candidate,
                children: vec![left.clone(), right.clone()],
            },
        );
    }
    for candidate_name in ["parent", "root"] {
        let candidate = fixtures::artifact(candidate_name)?;
        graph.generated_lineages.extend([
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: left.clone(),
                dependent: candidate.clone(),
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: right.clone(),
                dependent: candidate.clone(),
            },
        ]);
        graph.generated_witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: candidate,
                children: vec![left.clone(), right.clone()],
            },
        );
    }
    assert_eq!(
        graph.witnesses.len() + graph.generated_witnesses.len(),
        4_097
    );
    let last_generated = graph.generated_witnesses.pop().ok_or("generated witness")?;
    graph
        .generated_lineages
        .retain(|edge| edge.dependent != last_generated.dependent);
    assert_eq!(
        graph.witnesses.len() + graph.generated_witnesses.len(),
        4_096
    );
    assert_eq!(validate(&graph, graph.epoch), Ok(()));
    graph
        .generated_lineages
        .extend(last_generated.children.iter().map(|child| {
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: child.clone(),
                dependent: last_generated.dependent.clone(),
            }
        }));
    graph.generated_witnesses.push(last_generated);
    assert_eq!(validate(&graph, graph.epoch), Err(Error::Graph));
    Ok(())
}

#[test]
fn candidate_lineage_requires_nonempty_sources_and_candidate_version() -> super::support::TestResult
{
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_candidate_lineage, BoundSource, Error,
    };

    let graph = fixtures::snapshot()?;
    let parent = fixtures::artifact("parent")?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    assert_eq!(
        require_candidate_lineage(&graph, &parent, &[]),
        Err(Error::Graph)
    );

    let mut non_candidate = graph.clone();
    non_candidate.versions[2].kind =
        neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Cache;
    assert_eq!(
        require_candidate_lineage(&non_candidate, &parent, core::slice::from_ref(&left),),
        Err(Error::Graph)
    );
    assert_eq!(
        require_candidate_lineage(&graph, &left.artifact, core::slice::from_ref(&left)),
        Err(Error::Graph)
    );
    Ok(())
}

#[test]
fn candidate_lineage_requires_matching_counts_order_edges_and_source_versions(
) -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_candidate_lineage, BoundSource, Error,
    };

    let mut graph = fixtures::snapshot()?;
    let parent = fixtures::artifact("parent")?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    let right = BoundSource {
        artifact: fixtures::artifact("right")?,
        content: super::support::id(2),
    };

    // Keep the witness at one child while the declared edge count is zero.
    graph.lineages.retain(|edge| edge.dependent != parent);
    assert_eq!(
        require_candidate_lineage(&graph, &parent, core::slice::from_ref(&left)),
        Err(Error::Graph)
    );

    graph = fixtures::snapshot()?;
    graph.witnesses[1].children.pop();
    assert_eq!(
        require_candidate_lineage(
            &graph,
            &fixtures::artifact("root")?,
            &[
                BoundSource {
                    artifact: parent.clone(),
                    content: super::support::id(3),
                },
                right.clone(),
            ],
        ),
        Err(Error::Graph)
    );

    graph = fixtures::snapshot()?;
    let two_source_candidate = fixtures::artifact("two-source-candidate")?;
    graph.versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: two_source_candidate.clone(),
            content: super::support::id(60),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
        },
    );
    graph.lineages.extend([
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: left.artifact.clone(),
            dependent: two_source_candidate.clone(),
        },
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: right.artifact.clone(),
            dependent: two_source_candidate.clone(),
        },
    ]);
    graph.witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: two_source_candidate.clone(),
            children: vec![right.artifact.clone(), left.artifact.clone()],
        },
    );
    assert_eq!(
        require_candidate_lineage(
            &graph,
            &two_source_candidate,
            &[left.clone(), right.clone(),],
        ),
        Err(Error::Graph)
    );

    graph = fixtures::snapshot()?;
    graph.lineages[0].child = right.artifact.clone();
    assert_eq!(
        require_candidate_lineage(&graph, &parent, core::slice::from_ref(&left)),
        Err(Error::Graph)
    );

    graph = fixtures::snapshot()?;
    graph.versions[0].content = super::support::id(99);
    assert_eq!(
        require_candidate_lineage(&graph, &parent, core::slice::from_ref(&left)),
        Err(Error::Graph)
    );
    Ok(())
}

// The requested candidate lineage must not make an epoch with an absent digest current.
#[test]
fn candidate_lineage_rejects_absent_snapshot_epoch() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_candidate_lineage, BoundSource, Error,
    };

    let mut graph = fixtures::snapshot()?;
    graph.epoch = super::support::epoch(0);
    let parent = fixtures::artifact("parent")?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    assert_eq!(
        require_candidate_lineage(&graph, &parent, core::slice::from_ref(&left)),
        Err(Error::Epoch)
    );
    Ok(())
}

#[test]
fn current_source_set_cannot_be_empty() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{require_current, Error};

    let graph = fixtures::snapshot()?;
    assert_eq!(require_current(&graph, graph.epoch, &[]), Err(Error::Graph));
    Ok(())
}

// Each bound source is checked once. A repeated artifact, identical or with
// other content and next to its first entry or not, is malformed input, as
// require_candidate_lineage treats it, not a second currency check.
#[test]
fn current_source_set_cannot_repeat_an_artifact() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_current, BoundSource, Error,
    };

    let graph = fixtures::snapshot()?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    let right = BoundSource {
        artifact: fixtures::artifact("right")?,
        content: super::support::id(2),
    };
    assert_eq!(
        require_current(&graph, graph.epoch, &[left.clone(), right.clone()]),
        Ok(())
    );
    let other_content = BoundSource {
        content: super::support::id(99),
        ..left.clone()
    };
    for sources in [
        vec![left.clone(), left.clone()],
        vec![left.clone(), right, left.clone()],
        vec![left, other_content],
    ] {
        assert_eq!(
            require_current(&graph, graph.epoch, &sources),
            Err(Error::Graph)
        );
    }
    Ok(())
}

// A requested epoch mismatch is refused before checking source currency.
#[test]
fn current_source_check_rejects_a_mismatched_epoch() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_current, BoundSource, Error,
    };

    let graph = fixtures::snapshot()?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    assert_eq!(
        require_current(
            &graph,
            super::support::epoch(99),
            core::slice::from_ref(&left)
        ),
        Err(Error::Epoch)
    );
    Ok(())
}

// Both active and candidate status are current until a superseding edge appears.
#[test]
fn current_candidate_status_is_accepted_for_bound_source() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{require_current, BoundSource};

    let mut graph = fixtures::snapshot()?;
    graph.versions[2].status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate;
    let parent = BoundSource {
        artifact: fixtures::artifact("parent")?,
        content: super::support::id(3),
    };
    assert_eq!(
        require_current(&graph, graph.epoch, core::slice::from_ref(&parent)),
        Ok(())
    );
    Ok(())
}

#[test]
fn inferred_non_derived_edges_do_not_hide_lineage_dependencies() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::affected;
    use neural_stream_memory_ir_planner_core::{
        DependencyEdge, EdgeProvenance, InvalidationOutcome, RelationKind,
    };

    let mut graph = fixtures::snapshot()?;
    let left = fixtures::artifact("left")?;
    let parent = fixtures::artifact("parent")?;
    graph.edges.push(DependencyEdge {
        source: left.clone(),
        target: parent.clone(),
        relation: RelationKind::Supports,
        provenance: EdgeProvenance::Inferred,
    });
    let plan = affected(&graph, &left).map_err(|_| "mixed inferred dependency")?;
    let parent_step = plan
        .steps
        .iter()
        .find(|step| step.artifact_id == parent)
        .ok_or("parent invalidation step")?;
    assert_eq!(parent_step.outcome, InvalidationOutcome::Disable);

    graph = fixtures::snapshot()?;
    graph.edges.push(DependencyEdge {
        source: left.clone(),
        target: parent.clone(),
        relation: RelationKind::DerivedFrom,
        provenance: EdgeProvenance::Declared,
    });
    let plan = affected(&graph, &left).map_err(|_| "declared derived dependency")?;
    let parent_step = plan
        .steps
        .iter()
        .find(|step| step.artifact_id == parent)
        .ok_or("parent invalidation step")?;
    assert_eq!(parent_step.triggers.len(), 2);
    assert!(parent_step.triggers.iter().any(|trigger| {
        trigger.provenance == EdgeProvenance::Declared
            && trigger.relation == RelationKind::DerivedFrom
    }));
    assert!(parent_step.triggers.iter().any(|trigger| {
        trigger.provenance == EdgeProvenance::Inferred
            && trigger.relation == RelationKind::DerivedFrom
    }));

    Ok(())
}

// r[verify summary_zoom.invalidation.one_child_is_retracted]
#[test]
fn only_dependents_of_retracted_branch_are_disabled() -> super::support::TestResult {
    let mut graph = fixtures::snapshot()?;
    let plan = neural_stream_memory_ir_core::summary_zoom::invalidation::affected(
        &graph,
        &fixtures::artifact("left")?,
    )
    .map_err(|_| "closure")?;
    assert_eq!(plan.retracted_artifact, fixtures::artifact("left")?);
    assert_eq!(plan.steps.len(), 3);
    assert!(plan
        .steps
        .iter()
        .all(|step| step.outcome
            == neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable));
    let right_artifact = fixtures::artifact("right")?;
    assert!(!plan
        .steps
        .iter()
        .any(|step| step.artifact_id == right_artifact));
    graph.versions[0].status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let left = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    let right = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("right")?,
        content: super::support::id(2),
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            graph.epoch,
            &[left]
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            graph.epoch,
            &[right]
        ),
        Ok(())
    );
    Ok(())
}

// r[verify summary_zoom.invalidation.source_bytes_change_beneath_a_summary]
#[test]
fn predecessor_edge_and_content_drift_close_current_epoch_only() -> super::support::TestResult {
    let historical = fixtures::snapshot()?;
    let bound = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &historical,
            historical.epoch,
            core::slice::from_ref(&bound)
        ),
        Ok(())
    );
    let mut current = historical.clone();
    current.epoch = super::support::epoch(3);
    current.edges.push(fixtures::edge(fixtures::EdgeInput {
        source: "replacement",
        target: "left",
        relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
    })?);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &current,
            current.epoch,
            core::slice::from_ref(&bound)
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
    );
    current.edges.pop();
    current.versions[0].content = super::support::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &current,
            current.epoch,
            &[bound]
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &historical,
            historical.epoch,
            &[
                neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
                    artifact: fixtures::artifact("left")?,
                    content: super::support::id(1)
                }
            ]
        ),
        Ok(())
    );
    Ok(())
}

#[test]
fn missing_or_incomplete_graph_fails_closed() -> super::support::TestResult {
    let mut graph = fixtures::snapshot()?;
    let bound = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    graph.versions.remove(0);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            graph.epoch,
            core::slice::from_ref(&bound)
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    graph.edges.clear();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            graph.epoch,
            &[bound]
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    Ok(())
}

#[test]
fn missing_manifest_member_or_cached_dependent_refuses_closure() -> super::support::TestResult {
    let mut graph = fixtures::snapshot()?;
    let left = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_candidate_lineage(
            &graph,
            &fixtures::artifact("parent")?,
            core::slice::from_ref(&left)
        ),
        Ok(())
    );
    let cache_artifact = fixtures::artifact("cache")?;
    graph
        .lineages
        .retain(|edge| edge.dependent != cache_artifact);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::affected(
            &graph,
            &fixtures::artifact("left")?
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    graph = fixtures::snapshot()?;
    let left_artifact = fixtures::artifact("left")?;
    graph.lineages.retain(|edge| edge.child != left_artifact);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_candidate_lineage(
            &graph,
            &fixtures::artifact("parent")?,
            &[left]
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    graph = fixtures::snapshot()?;
    let right_artifact = fixtures::artifact("right")?;
    let root_artifact = fixtures::artifact("root")?;
    graph
        .lineages
        .retain(|edge| !(edge.child == right_artifact && edge.dependent == root_artifact));
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::affected(
            &graph,
            &fixtures::artifact("right")?
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    Ok(())
}

#[test]
fn retention_inventory_requires_both_canonical_manifests_and_cache_without_sibling(
) -> super::support::TestResult {
    let graph = fixtures::snapshot()?;
    let left = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    let manifests = [
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::Manifest {
            artifact: fixtures::artifact("parent")?,
            content: super::support::id(3),
            manifest: super::support::id(90),
        },
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::Manifest {
            artifact: fixtures::artifact("root")?,
            content: super::support::id(4),
            manifest: super::support::id(91),
        },
    ];
    let copies =
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::required_copies(
            &graph, &left, &manifests,
        )
        .map_err(|_| "complete derivative inventory")?;
    assert_eq!(copies.len(), 6);
    for byte in [1, 3, 4, 5, 90, 91] {
        assert!(copies.contains(&super::support::id(byte)));
    }
    assert!(!copies.contains(&super::support::id(2)));
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::required_copies(
            &graph,
            &left,
            &manifests[..1],
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    let mut incomplete = graph;
    incomplete.witnesses.pop();
    assert!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::required_copies(
            &incomplete,
            &left,
            &manifests,
        )
        .is_err()
    );
    Ok(())
}

// Epoch rejection precedes the source lookup when both facts are unavailable.
#[test]
fn retention_inventory_preserves_absent_epoch_error_precedence() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::retention::required_copies;
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{BoundSource, Error};

    let mut graph = fixtures::snapshot()?;
    graph.epoch = super::support::epoch(0);
    let unbound = BoundSource {
        artifact: fixtures::artifact("unbound-source")?,
        content: super::support::id(1),
    };
    assert_eq!(required_copies(&graph, &unbound, &[]), Err(Error::Epoch));
    Ok(())
}

#[test]
fn retention_inventory_rejects_unbound_mismatched_and_extra_manifests() -> super::support::TestResult
{
    use neural_stream_memory_ir_core::summary_zoom::invalidation::retention::{
        required_copies, Manifest,
    };
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{BoundSource, Error};

    let graph = fixtures::snapshot()?;
    let left = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(1),
    };
    let complete = [
        Manifest {
            artifact: fixtures::artifact("parent")?,
            content: super::support::id(3),
            manifest: super::support::id(90),
        },
        Manifest {
            artifact: fixtures::artifact("root")?,
            content: super::support::id(4),
            manifest: super::support::id(91),
        },
    ];

    let wrong_root_content = BoundSource {
        artifact: fixtures::artifact("left")?,
        content: super::support::id(2),
    };
    assert_eq!(
        required_copies(&graph, &wrong_root_content, &complete),
        Err(Error::Graph)
    );

    let derived_root = BoundSource {
        artifact: fixtures::artifact("parent")?,
        content: super::support::id(3),
    };
    assert_eq!(
        required_copies(&graph, &derived_root, &complete),
        Err(Error::Graph)
    );
    let root_manifest = [Manifest {
        artifact: fixtures::artifact("root")?,
        content: super::support::id(4),
        manifest: super::support::id(91),
    }];
    assert_eq!(
        required_copies(&graph, &derived_root, &root_manifest),
        Err(Error::Graph)
    );

    // Two manifests for one candidate, and none for the other: the count still
    // matches the closure, so the duplicate must be caught by the lookup.
    let duplicated = [
        complete[0].clone(),
        Manifest {
            manifest: super::support::id(92),
            ..complete[0].clone()
        },
    ];
    assert_eq!(
        required_copies(&graph, &left, &duplicated),
        Err(Error::Graph)
    );

    let mut wrong_content = complete.clone();
    wrong_content[0].content = super::support::id(99);
    assert_eq!(
        required_copies(&graph, &left, &wrong_content),
        Err(Error::Graph)
    );

    let mut unbound_manifest = complete.clone();
    unbound_manifest[0].manifest = super::support::id(0);
    assert_eq!(
        required_copies(&graph, &left, &unbound_manifest),
        Err(Error::Graph)
    );

    let mut extra = complete.to_vec();
    extra.push(Manifest {
        artifact: fixtures::artifact("right")?,
        content: super::support::id(2),
        manifest: super::support::id(93),
    });
    // The extra manifest is refused, and the complete pair still yields exactly
    // the source, both derived payloads, the cached projection and both
    // manifests.
    assert_eq!(required_copies(&graph, &left, &extra), Err(Error::Graph));
    let copies = required_copies(&graph, &left, &[extra[0].clone(), extra[1].clone()])
        .map_err(|_| "complete inventory")?;
    assert_eq!(copies.len(), 6);
    for byte in [1, 3, 4, 5, 90, 91] {
        assert!(copies.contains(&super::support::id(byte)));
    }
    assert!(!copies.contains(&super::support::id(2)));
    Ok(())
}

// Malformed graph channels are refused before any dependent closure is computed:
// duplicate nodes, edges or lineages, absent content, unknown endpoints, a
// self-lineage, a source acting as a dependent, and an over-wide witness.
#[test]
fn malformed_graph_channels_are_refused() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        validate, Error, Lineage, Witness,
    };

    let graph = fixtures::snapshot()?;
    assert_eq!(validate(&graph, graph.epoch), Ok(()));

    let mut duplicate_node = graph.clone();
    duplicate_node
        .versions
        .push(duplicate_node.versions[0].clone());
    assert_eq!(validate(&duplicate_node, graph.epoch), Err(Error::Graph));

    let mut duplicate_edge = graph.clone();
    duplicate_edge.edges.push(duplicate_edge.edges[0].clone());
    assert_eq!(validate(&duplicate_edge, graph.epoch), Err(Error::Graph));

    let mut absent_content = graph.clone();
    absent_content.versions[0].content = super::support::id(0);
    assert_eq!(validate(&absent_content, graph.epoch), Err(Error::Graph));

    let mut unknown_endpoint = graph.clone();
    unknown_endpoint
        .edges
        .push(fixtures::edge(fixtures::EdgeInput {
            source: "left",
            target: "absent-artifact",
            relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
        })?);
    assert_eq!(validate(&unknown_endpoint, graph.epoch), Err(Error::Graph));

    let mut source_dependent = graph.clone();
    source_dependent.lineages.push(Lineage {
        child: fixtures::artifact("parent")?,
        dependent: fixtures::artifact("left")?,
    });
    assert_eq!(validate(&source_dependent, graph.epoch), Err(Error::Graph));

    let mut wide_witness = graph;
    wide_witness.witnesses.push(Witness {
        dependent: fixtures::artifact("cache")?,
        children: (0..65)
            .map(|_| fixtures::artifact("parent"))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "artifact")?,
    });
    assert_eq!(
        validate(&wide_witness, wide_witness.epoch),
        Err(Error::Graph)
    );
    Ok(())
}

// Both endpoints of every dependency edge and lineage must name a known version.
#[test]
fn unknown_dependency_sources_and_lineage_dependents_are_refused() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{validate, Error, Lineage};

    let graph = fixtures::snapshot()?;
    let mut unknown_edge_source = graph.clone();
    unknown_edge_source
        .edges
        .push(fixtures::edge(fixtures::EdgeInput {
            source: "absent-source",
            target: "left",
            relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
        })?);
    assert_eq!(
        validate(&unknown_edge_source, graph.epoch),
        Err(Error::Graph)
    );

    let mut unknown_lineage_dependent = graph.clone();
    unknown_lineage_dependent.lineages.push(Lineage {
        child: fixtures::artifact("left")?,
        dependent: fixtures::artifact("absent-dependent")?,
    });
    assert_eq!(
        validate(&unknown_lineage_dependent, graph.epoch),
        Err(Error::Graph)
    );
    Ok(())
}

// A witness wider than 64 children and a lineage whose child is its own
// dependent are refused even when every other graph fact lines up.
#[test]
fn wide_witnesses_and_self_lineages_are_refused() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        validate, Error, Lineage, Snapshot, Version, VersionKind, Witness,
    };

    let source = |name: String, byte: u8| -> Result<Version, &'static str> {
        Ok(Version {
            artifact: neural_stream_memory_ir_contracts_core::ArtifactId::parse(&name)
                .map_err(|_| "artifact")?,
            content: super::support::id(byte),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: VersionKind::Source,
        })
    };
    let candidate = Version {
        artifact: fixtures::artifact("parent")?,
        content: super::support::id(200),
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        kind: VersionKind::Candidate,
    };
    let mut versions = vec![candidate.clone(), source("base".to_string(), 201)?];
    let mut lineages = vec![Lineage {
        child: fixtures::artifact("base")?,
        dependent: candidate.artifact.clone(),
    }];
    let mut children = vec![fixtures::artifact("base")?];
    for index in 0..64_u8 {
        let name = format!("wide-{index}");
        versions.push(source(name.clone(), index.saturating_add(1))?);
        let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&name)
            .map_err(|_| "artifact")?;
        lineages.push(Lineage {
            child: artifact.clone(),
            dependent: candidate.artifact.clone(),
        });
        children.push(artifact);
    }
    assert_eq!(children.len(), 65);
    let wide = Snapshot {
        epoch: super::support::epoch(2),
        versions,
        edges: Vec::new(),
        lineages,
        witnesses: vec![Witness {
            dependent: candidate.artifact.clone(),
            children,
        }],
        generated_lineages: Vec::new(),
        generated_witnesses: Vec::new(),
    };
    assert_eq!(validate(&wide, wide.epoch), Err(Error::Graph));

    let mut narrow = wide.clone();
    narrow.witnesses[0].children.pop();
    narrow.lineages.pop();
    assert_eq!(validate(&narrow, narrow.epoch), Ok(()));

    let mut self_lineage = narrow;
    self_lineage.witnesses[0].children.pop();
    self_lineage.lineages.pop();
    self_lineage.witnesses[0]
        .children
        .push(candidate.artifact.clone());
    self_lineage.lineages.push(Lineage {
        child: candidate.artifact.clone(),
        dependent: candidate.artifact.clone(),
    });
    assert_eq!(
        validate(&self_lineage, self_lineage.epoch),
        Err(Error::Graph)
    );
    Ok(())
}

// A candidate may not be its own lineage child, even when the witness lists it.
#[test]
fn a_candidate_cannot_be_its_own_lineage_child() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        validate, Error, Lineage, Snapshot, VersionKind, Witness,
    };

    let mut minimal = Snapshot {
        epoch: super::support::epoch(5),
        versions: vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: fixtures::artifact("parent")?,
                content: super::support::id(210),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: VersionKind::Candidate,
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: fixtures::artifact("base")?,
                content: super::support::id(211),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: VersionKind::Source,
            },
        ],
        edges: Vec::new(),
        lineages: vec![Lineage {
            child: fixtures::artifact("base")?,
            dependent: fixtures::artifact("parent")?,
        }],
        witnesses: vec![Witness {
            dependent: fixtures::artifact("parent")?,
            children: vec![fixtures::artifact("base")?],
        }],
        generated_lineages: Vec::new(),
        generated_witnesses: Vec::new(),
    };
    assert_eq!(validate(&minimal, minimal.epoch), Ok(()));
    minimal.lineages.push(Lineage {
        child: fixtures::artifact("parent")?,
        dependent: fixtures::artifact("parent")?,
    });
    minimal.witnesses[0]
        .children
        .push(fixtures::artifact("parent")?);
    assert_eq!(validate(&minimal, minimal.epoch), Err(Error::Graph));
    Ok(())
}

// A valid candidate graph rejects a caller's source roster with the wrong cardinality.
#[test]
fn candidate_lineage_requires_exact_source_count() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_candidate_lineage, BoundSource, Error,
    };

    let graph = fixtures::snapshot()?;
    let sources = [
        BoundSource {
            artifact: fixtures::artifact("left")?,
            content: super::support::id(1),
        },
        BoundSource {
            artifact: fixtures::artifact("right")?,
            content: super::support::id(2),
        },
    ];
    assert_eq!(
        require_candidate_lineage(&graph, &fixtures::artifact("parent")?, &sources),
        Err(Error::Graph)
    );
    Ok(())
}

// Identical inferred dependencies in edge and lineage channels collapse before planning.
#[test]
fn repeated_inferred_dependency_across_channels_is_planned_once() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::affected;
    use neural_stream_memory_ir_planner_core::{
        DependencyEdge, EdgeProvenance, InvalidationOutcome, RelationKind,
    };

    let mut graph = fixtures::snapshot()?;
    let left = fixtures::artifact("left")?;
    let parent = fixtures::artifact("parent")?;
    graph.edges.push(DependencyEdge {
        source: left.clone(),
        target: parent.clone(),
        relation: RelationKind::DerivedFrom,
        provenance: EdgeProvenance::Inferred,
    });
    let plan = affected(&graph, &left).map_err(|_| "deduplicated inferred dependency")?;
    let parent_step = plan
        .steps
        .iter()
        .find(|step| step.artifact_id == parent)
        .ok_or("parent invalidation step")?;
    assert_eq!(parent_step.outcome, InvalidationOutcome::Disable);
    assert_eq!(parent_step.triggers.len(), 1);
    assert_eq!(parent_step.triggers[0].relation, RelationKind::DerivedFrom);
    assert_eq!(parent_step.triggers[0].provenance, EdgeProvenance::Inferred);
    Ok(())
}
