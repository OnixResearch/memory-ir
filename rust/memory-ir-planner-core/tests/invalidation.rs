#[derive(Debug)]
enum TestError {
    Identity(neural_stream_memory_ir_contracts_core::DomainError),
    Graph(neural_stream_memory_ir_planner_core::GraphError),
}

impl core::fmt::Display for TestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Identity(error) => write!(formatter, "{error:?}"),
            Self::Graph(error) => write!(formatter, "{error:?}"),
        }
    }
}

impl std::error::Error for TestError {}

impl From<neural_stream_memory_ir_contracts_core::DomainError> for TestError {
    fn from(error: neural_stream_memory_ir_contracts_core::DomainError) -> Self {
        Self::Identity(error)
    }
}

impl From<neural_stream_memory_ir_planner_core::GraphError> for TestError {
    fn from(error: neural_stream_memory_ir_planner_core::GraphError) -> Self {
        Self::Graph(error)
    }
}

macro_rules! id {
    ($value:expr) => {
        neural_stream_memory_ir_contracts_core::ArtifactId::parse($value)?
    };
}

macro_rules! edge {
    ($source:expr, $target:expr, $relation:expr) => {
        neural_stream_memory_ir_planner_core::DependencyEdge {
            source: id!($source),
            target: id!($target),
            relation: $relation,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        }
    };
}

#[test]
fn cascade_is_complete_ordered_and_dry_run() -> Result<(), TestError> {
    let nodes = vec![
        id!("evidence"),
        id!("claim"),
        id!("rule"),
        id!("skill"),
        id!("unrelated"),
    ];
    let edges = vec![
        edge!(
            "evidence",
            "claim",
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
        ),
        edge!(
            "claim",
            "rule",
            neural_stream_memory_ir_planner_core::RelationKind::Supports
        ),
        edge!(
            "rule",
            "skill",
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
        ),
    ];
    let nodes_before = nodes.clone();
    let edges_before = edges.clone();

    let plan =
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence"))?;

    assert_eq!(nodes, nodes_before);
    assert_eq!(edges, edges_before);
    assert_eq!(plan.steps.len(), 3);
    assert_eq!(plan.steps[0].artifact_id, id!("claim"));
    assert_eq!(plan.steps[0].distance, 1);
    assert_eq!(
        plan.steps[0].outcome,
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable
    );
    assert_eq!(plan.steps[1].artifact_id, id!("rule"));
    assert_eq!(plan.steps[1].distance, 2);
    assert_eq!(
        plan.steps[1].outcome,
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Taint
    );
    assert_eq!(plan.steps[2].artifact_id, id!("skill"));
    assert_eq!(plan.steps[2].distance, 3);
    assert_eq!(
        plan.steps[2].outcome,
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable
    );
    let unrelated = id!("unrelated");
    assert!(!plan.steps.iter().any(|step| step.artifact_id == unrelated));
    Ok(())
}

#[test]
fn strongest_outcome_and_nearest_distance_win() -> Result<(), TestError> {
    let nodes = vec![id!("evidence"), id!("claim"), id!("rule")];
    let edges = vec![
        edge!(
            "evidence",
            "claim",
            neural_stream_memory_ir_planner_core::RelationKind::Supports
        ),
        edge!(
            "claim",
            "rule",
            neural_stream_memory_ir_planner_core::RelationKind::Supports
        ),
        edge!(
            "evidence",
            "rule",
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
        ),
    ];

    let plan =
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence"))?;
    let rule_id = id!("rule");
    let Some(rule) = plan.steps.iter().find(|step| step.artifact_id == rule_id) else {
        return Err(
            neural_stream_memory_ir_contracts_core::DomainError::EmptyField("rule_step").into(),
        );
    };
    assert_eq!(rule.distance, 1);
    assert_eq!(
        rule.outcome,
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable
    );
    assert_eq!(rule.triggers.len(), 2);
    Ok(())
}

#[test]
fn cycle_terminates_and_does_not_invalidate_root() -> Result<(), TestError> {
    let nodes = vec![id!("evidence"), id!("claim")];
    let edges = vec![
        edge!(
            "evidence",
            "claim",
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
        ),
        edge!(
            "claim",
            "evidence",
            neural_stream_memory_ir_planner_core::RelationKind::Supports
        ),
    ];

    let plan =
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence"))?;
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].artifact_id, id!("claim"));
    Ok(())
}

#[test]
fn unknown_root_and_endpoint_fail_closed() -> Result<(), TestError> {
    let nodes = vec![id!("evidence"), id!("claim")];
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &[], &id!("missing")),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::UnknownRetractionRoot {
                artifact_id: id!("missing"),
            },
        )
    );

    let edges = vec![edge!(
        "evidence",
        "missing",
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
    )];
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence")),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::UnknownEdgeEndpoint {
                artifact_id: id!("missing"),
            },
        )
    );
    Ok(())
}

#[test]
fn graph_limits_fail_closed_before_allocation_growth() -> Result<(), TestError> {
    let nodes = (0..4_097)
        .map(|index| {
            neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!("node-{index}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &[], &id!("node-0")),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::GraphLimitExceeded {
                resource: "graph_nodes",
                limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(4_096),
                observed: neural_stream_memory_ir_contracts_core::ItemCount::from_items(4_097),
            },
        )
    );

    let nodes = vec![id!("evidence"), id!("claim")];
    let repeated = edge!(
        "evidence",
        "claim",
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
    );
    let edges = vec![repeated; 16_385];
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence")),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::GraphLimitExceeded {
                resource: "graph_edges",
                limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(16_384),
                observed: neural_stream_memory_ir_contracts_core::ItemCount::from_items(16_385),
            },
        )
    );
    Ok(())
}

#[test]
fn duplicate_nodes_and_edges_fail_closed() -> Result<(), TestError> {
    let duplicate_nodes = vec![id!("evidence"), id!("evidence")];
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(
            &duplicate_nodes,
            &[],
            &id!("evidence"),
        ),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::DuplicateNode {
                artifact_id: id!("evidence"),
            }
        )
    );

    let nodes = vec![id!("evidence"), id!("claim")];
    let dependency = edge!(
        "evidence",
        "claim",
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
    );
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(
            &nodes,
            &[dependency.clone(), dependency.clone()],
            &id!("evidence"),
        ),
        Err(neural_stream_memory_ir_planner_core::GraphError::DuplicateEdge { edge: dependency })
    );
    Ok(())
}

// The declared limits are inclusive: exactly the maximum is a legal graph.
#[test]
fn graph_limits_accept_exactly_the_declared_maximum() -> Result<(), TestError> {
    let nodes = (0..4_096)
        .map(|index| {
            neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!("node-{index}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let chain: Vec<_> = nodes
        .windows(2)
        .map(
            |pair| neural_stream_memory_ir_planner_core::DependencyEdge {
                source: pair[0].clone(),
                target: pair[1].clone(),
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
            },
        )
        .collect();
    let plan = neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &chain, &nodes[0])?;
    assert_eq!(plan.steps.len(), 4_095);
    assert_eq!(plan.steps[0].distance, 1);
    assert_eq!(plan.steps[4_094].distance, 4_095);

    let mut edges = Vec::with_capacity(16_384);
    for node in &nodes {
        for relation in [
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
            neural_stream_memory_ir_planner_core::RelationKind::Supports,
            neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
            neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
        ] {
            edges.push(neural_stream_memory_ir_planner_core::DependencyEdge {
                source: node.clone(),
                target: nodes[0].clone(),
                relation,
                provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
            });
        }
    }
    assert_eq!(edges.len(), 16_384);
    let plan = neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &nodes[0])?;
    assert!(plan.steps.is_empty());
    Ok(())
}

// Each relation maps to its declared outcome, and a merge keeps the strongest
// outcome, the nearest distance, sorted unique triggers, and revisits only when
// one of those changes.
#[test]
fn relations_map_to_outcomes_and_merges_keep_strength_distance_and_triggers(
) -> Result<(), TestError> {
    use neural_stream_memory_ir_contracts_core::ArtifactId;
    use neural_stream_memory_ir_planner_core::{
        EdgeProvenance, InvalidationOutcome, InvalidationStep, InvalidationTrigger, RelationKind,
    };

    assert_eq!(
        RelationKind::DerivedFrom.invalidation_outcome(),
        InvalidationOutcome::Disable
    );
    assert_eq!(
        RelationKind::Supports.invalidation_outcome(),
        InvalidationOutcome::Taint
    );
    assert_eq!(
        RelationKind::Contradicts.invalidation_outcome(),
        InvalidationOutcome::Reevaluate
    );
    assert_eq!(
        RelationKind::Supersedes.invalidation_outcome(),
        InvalidationOutcome::Reevaluate
    );

    let artifact = ArtifactId::parse("target")?;
    let trigger = |relation| InvalidationTrigger {
        from: ArtifactId::parse("source").unwrap_or_else(|_| artifact.clone()),
        relation,
        provenance: EdgeProvenance::Declared,
    };
    let step = InvalidationStep::with_trigger(
        artifact.clone(),
        InvalidationOutcome::Reevaluate,
        trigger(RelationKind::DerivedFrom),
        5,
    );
    let (nearer, is_enqueued) = step.clone().merge_trigger(
        InvalidationOutcome::Reevaluate,
        trigger(RelationKind::DerivedFrom),
        3,
    );
    assert!(is_enqueued);
    assert_eq!(nearer.distance, 3);
    assert_eq!(nearer.triggers.len(), 1);

    let (repeated, is_enqueued) = nearer.clone().merge_trigger(
        InvalidationOutcome::Reevaluate,
        trigger(RelationKind::DerivedFrom),
        3,
    );
    assert!(!is_enqueued);
    assert_eq!(repeated.triggers.len(), 1);

    let (stronger, is_enqueued) = repeated.clone().merge_trigger(
        InvalidationOutcome::Disable,
        trigger(RelationKind::Supports),
        7,
    );
    assert!(is_enqueued);
    assert_eq!(stronger.outcome, InvalidationOutcome::Disable);
    assert_eq!(stronger.distance, 3);
    assert_eq!(stronger.triggers.len(), 2);
    assert!(stronger.triggers.windows(2).all(|pair| pair[0] < pair[1]));
    Ok(())
}

// An edge may not name an artifact outside the declared node set, on either
// endpoint, and a repeated edge is refused.
#[test]
fn unknown_edge_endpoints_and_duplicate_edges_are_refused() -> Result<(), TestError> {
    let nodes = vec![id!("evidence"), id!("claim")];
    let retracted = id!("evidence");
    let ghost_source = edge!(
        "ghost",
        "claim",
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
    );
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(
            &nodes,
            &[ghost_source],
            &retracted
        ),
        Err(
            neural_stream_memory_ir_planner_core::GraphError::UnknownEdgeEndpoint {
                artifact_id: id!("ghost"),
            }
        )
    );

    let dependency = edge!(
        "evidence",
        "claim",
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
    );
    assert_eq!(
        neural_stream_memory_ir_planner_core::plan_invalidation(
            &nodes,
            &[dependency.clone(), dependency.clone()],
            &retracted,
        ),
        Err(neural_stream_memory_ir_planner_core::GraphError::DuplicateEdge { edge: dependency })
    );
    Ok(())
}

// A merged step returns its immediate triggers in deterministic order.
#[test]
fn merged_triggers_are_sorted_independently_of_edge_order() -> Result<(), TestError> {
    use neural_stream_memory_ir_planner_core::{EdgeProvenance, InvalidationTrigger, RelationKind};

    let nodes = vec![id!("evidence"), id!("claim")];
    let edges = vec![
        edge!("evidence", "claim", RelationKind::Supports),
        edge!("evidence", "claim", RelationKind::DerivedFrom),
    ];
    let plan =
        neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &id!("evidence"))?;

    assert_eq!(plan.steps.len(), 1);
    assert_eq!(
        plan.steps[0].triggers,
        [
            InvalidationTrigger {
                from: id!("evidence"),
                relation: RelationKind::DerivedFrom,
                provenance: EdgeProvenance::Declared,
            },
            InvalidationTrigger {
                from: id!("evidence"),
                relation: RelationKind::Supports,
                provenance: EdgeProvenance::Declared,
            },
        ]
    );
    Ok(())
}
