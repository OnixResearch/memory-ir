pub(crate) const MAX_GRAPH_NODES: usize = 4_096;
const MAX_GRAPH_EDGES: usize = 16_384;
pub(crate) const MAX_GRAPH_NODES_ERROR: neural_stream_memory_ir_contracts_core::ItemCount =
    neural_stream_memory_ir_contracts_core::ItemCount::from_items(4_096);
const MAX_GRAPH_EDGES_ERROR: neural_stream_memory_ir_contracts_core::ItemCount =
    neural_stream_memory_ir_contracts_core::ItemCount::from_items(16_384);

type PropagationResult = Result<crate::records::PropagationState, crate::GraphError>;

/// Compute a deterministic invalidation closure without mutating graph input.
pub fn plan_invalidation(
    nodes: &[neural_stream_memory_ir_contracts_core::ArtifactId],
    edges: &[crate::graph::DependencyEdge],
    retracted: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<crate::graph::InvalidationPlan, crate::GraphError> {
    validate_input(nodes, edges, retracted)?;
    let limits = crate::records::InvalidationLimits {
        affected_count: nodes.len().saturating_sub(1),
        queue_count: nodes.len().saturating_mul(3).saturating_add(1),
    };
    let affected = propagate(edges, retracted, &limits)?;
    let mut steps: alloc::vec::Vec<crate::graph::InvalidationStep> =
        affected.into_values().collect();
    steps.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then_with(|| left.artifact_id.cmp(&right.artifact_id))
    });
    Ok(crate::graph::InvalidationPlan {
        retracted_artifact: retracted.clone(),
        steps,
    })
}

pub(crate) fn validate_graph(
    nodes: &[neural_stream_memory_ir_contracts_core::ArtifactId],
    edges: &[crate::graph::DependencyEdge],
) -> Result<
    alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
    crate::GraphError,
> {
    crate::records::validate_input_limit(crate::records::CountLimit {
        resource: "graph_nodes",
        observed: crate::records::LocalItemCount::new(nodes.len()),
        limit: crate::records::LocalItemCount::new(MAX_GRAPH_NODES),
        error_limit: MAX_GRAPH_NODES_ERROR,
    })?;
    crate::records::validate_input_limit(crate::records::CountLimit {
        resource: "graph_edges",
        observed: crate::records::LocalItemCount::new(edges.len()),
        limit: crate::records::LocalItemCount::new(MAX_GRAPH_EDGES),
        error_limit: MAX_GRAPH_EDGES_ERROR,
    })?;
    let mut known = alloc::collections::BTreeSet::new();
    for node in nodes {
        if !known.insert(node.clone()) {
            return Err(crate::GraphError::DuplicateNode {
                artifact_id: node.clone(),
            });
        }
    }
    validate_edges(edges, &known)?;
    Ok(known)
}

fn validate_input(
    nodes: &[neural_stream_memory_ir_contracts_core::ArtifactId],
    edges: &[crate::graph::DependencyEdge],
    retracted: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<(), crate::GraphError> {
    let known = validate_graph(nodes, edges)?;
    if !known.contains(retracted) {
        return Err(crate::GraphError::UnknownRetractionRoot {
            artifact_id: retracted.clone(),
        });
    }
    Ok(())
}

fn validate_edges(
    edges: &[crate::graph::DependencyEdge],
    known: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> Result<(), crate::GraphError> {
    let mut unique_edges = alloc::collections::BTreeSet::new();
    for edge in edges {
        validate_edge(edge, known)?;
        if !unique_edges.insert(edge.clone()) {
            return Err(crate::GraphError::DuplicateEdge { edge: edge.clone() });
        }
    }
    Ok(())
}

fn validate_edge(
    edge: &crate::graph::DependencyEdge,
    known: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> Result<(), crate::GraphError> {
    if !known.contains(&edge.source) {
        return Err(crate::GraphError::UnknownEdgeEndpoint {
            artifact_id: edge.source.clone(),
        });
    }
    if !known.contains(&edge.target) {
        return Err(crate::GraphError::UnknownEdgeEndpoint {
            artifact_id: edge.target.clone(),
        });
    }
    Ok(())
}

fn propagate(
    edges: &[crate::graph::DependencyEdge],
    retracted: &neural_stream_memory_ir_contracts_core::ArtifactId,
    limits: &crate::records::InvalidationLimits,
) -> Result<
    alloc::collections::BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
    crate::GraphError,
> {
    let mut queue = alloc::vec::Vec::with_capacity(limits.queue_count);
    queue.push((retracted.clone(), 0_u32));
    walk(
        crate::records::PropagationState {
            queue,
            cursor: 0,
            affected: alloc::collections::BTreeMap::new(),
        },
        edges,
        retracted,
        limits,
    )
}

fn walk(
    mut state: crate::records::PropagationState,
    edges: &[crate::graph::DependencyEdge],
    retracted: &neural_stream_memory_ir_contracts_core::ArtifactId,
    limits: &crate::records::InvalidationLimits,
) -> Result<
    alloc::collections::BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
    crate::GraphError,
> {
    while state.cursor < state.queue.len() {
        let (source, distance) = state.queue[state.cursor].clone();
        state.cursor = state.cursor.saturating_add(1);
        state = propagate_source(crate::records::SourcePropagation {
            edges,
            retracted,
            limits,
            state,
            source,
            next_distance: distance.saturating_add(1),
        })?;
    }
    Ok(state.affected)
}

fn propagate_source(input: crate::records::SourcePropagation<'_>) -> PropagationResult {
    let mut state = input.state;
    for edge in input
        .edges
        .iter()
        .filter(|edge| edge.source == input.source)
    {
        if edge.target == *input.retracted {
            continue;
        }
        state = propagate_edge(state, edge, input.next_distance, input.limits)?;
    }
    Ok(state)
}

fn propagate_edge(
    mut state: crate::records::PropagationState,
    edge: &crate::graph::DependencyEdge,
    next_distance: u32,
    limits: &crate::records::InvalidationLimits,
) -> PropagationResult {
    let applied = apply_edge(crate::records::EdgeInput {
        affected: state.affected,
        edge,
        next_distance,
        max_affected_count: limits.affected_count,
    })?;
    state.affected = applied.affected;
    state.queue = push_next(state.queue, applied.next, limits.queue_count)?;
    Ok(state)
}

fn push_next(
    mut queue: alloc::vec::Vec<(neural_stream_memory_ir_contracts_core::ArtifactId, u32)>,
    next: Option<(neural_stream_memory_ir_contracts_core::ArtifactId, u32)>,
    max_queue_count: usize,
) -> Result<
    alloc::vec::Vec<(neural_stream_memory_ir_contracts_core::ArtifactId, u32)>,
    crate::GraphError,
> {
    if let Some(next_entry) = next {
        if queue.len() >= max_queue_count {
            return Err(crate::records::make_limit_error(
                crate::records::LimitErrorFacts {
                    resource: "invalidation_queue",
                    limit: crate::records::LocalItemCount::new(max_queue_count),
                    observed: crate::records::LocalItemCount::new(queue.len().saturating_add(1)),
                },
            )?);
        }
        queue.push(next_entry);
    }
    Ok(queue)
}

fn apply_edge(
    mut input: crate::records::EdgeInput<'_>,
) -> Result<crate::records::EdgeApplication, crate::GraphError> {
    let outcome = input.edge.relation.invalidation_outcome();
    let trigger = trigger_for(input.edge);
    if let Some(current) = input.affected.remove(&input.edge.target) {
        return Ok(update_existing(input, current, outcome, trigger));
    }
    insert_new(input, outcome, trigger)
}

fn trigger_for(edge: &crate::graph::DependencyEdge) -> crate::graph::InvalidationTrigger {
    crate::graph::InvalidationTrigger {
        from: edge.source.clone(),
        relation: edge.relation,
        provenance: edge.provenance,
    }
}

fn update_existing(
    mut input: crate::records::EdgeInput<'_>,
    current: crate::graph::InvalidationStep,
    outcome: crate::graph::InvalidationOutcome,
    trigger: crate::graph::InvalidationTrigger,
) -> crate::records::EdgeApplication {
    let (current, is_enqueued) = current.merge_trigger(outcome, trigger, input.next_distance);
    let nearest = current.distance;
    input.affected.insert(input.edge.target.clone(), current);
    crate::records::EdgeApplication {
        affected: input.affected,
        next: is_enqueued.then(|| (input.edge.target.clone(), nearest)),
    }
}

fn insert_new(
    mut input: crate::records::EdgeInput<'_>,
    outcome: crate::graph::InvalidationOutcome,
    trigger: crate::graph::InvalidationTrigger,
) -> Result<crate::records::EdgeApplication, crate::GraphError> {
    validate_affected_capacity(crate::records::LimitErrorFacts {
        resource: "invalidation_affected",
        limit: crate::records::LocalItemCount::new(input.max_affected_count),
        observed: crate::records::LocalItemCount::new(input.affected.len().saturating_add(1)),
    })?;
    let step = crate::graph::InvalidationStep::with_trigger(
        input.edge.target.clone(),
        outcome,
        trigger,
        input.next_distance,
    );
    input.affected.insert(input.edge.target.clone(), step);
    Ok(crate::records::EdgeApplication {
        affected: input.affected,
        next: Some((input.edge.target.clone(), input.next_distance)),
    })
}

fn validate_affected_capacity(
    facts: crate::records::LimitErrorFacts,
) -> Result<(), crate::GraphError> {
    if facts.observed.get() > facts.limit.get() {
        return Err(crate::records::make_limit_error(facts)?);
    }
    Ok(())
}
