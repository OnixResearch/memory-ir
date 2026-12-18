pub(super) fn execute(
    suite: &super::model::Suite,
) -> Result<Vec<super::model::Observation>, super::model::Error> {
    if suite.schema != super::model::SCHEMA {
        return Err(super::model::Error::UnsupportedSchema(suite.schema.clone()));
    }
    let cases = sorted_cases(suite);
    validate_case_ids(&cases)?;
    cases
        .into_iter()
        .map(observe_case)
        .collect::<Result<Vec<_>, _>>()
}

fn sorted_cases(suite: &super::model::Suite) -> Vec<&super::model::Case> {
    let mut cases = suite.cases.iter().collect::<Vec<_>>();
    cases.sort_by(|left, right| left.id.cmp(&right.id));
    cases
}

fn validate_case_ids(cases: &[&super::model::Case]) -> Result<(), super::model::Error> {
    let mut seen = std::collections::BTreeSet::new();
    for case in cases {
        if case.id.is_empty() || !seen.insert(case.id.clone()) {
            return Err(super::model::Error::InvalidCaseIdentity(case.id.clone()));
        }
    }
    Ok(())
}

fn observe_case(
    case: &super::model::Case,
) -> Result<super::model::Observation, super::model::Error> {
    let observed_closure = execute_case(case)?;
    Ok(super::model::Observation {
        id: case.id.clone(),
        exact_match: observed_closure == case.expected_closure,
        expected_closure: case.expected_closure.clone(),
        observed_closure,
    })
}

fn execute_case(
    case: &super::model::Case,
) -> Result<Vec<super::model::Closure>, super::model::Error> {
    let nodes = case
        .nodes
        .iter()
        .map(|value| neural_stream_memory_ir_contracts_core::ArtifactId::parse(value.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    let edges = case
        .edges
        .iter()
        .map(domain_edge)
        .collect::<Result<Vec<_>, _>>()?;
    let retracted =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(case.retracted.clone())?;
    let plan = neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, &retracted)?;
    Ok(plan.steps.into_iter().map(closure).collect())
}

fn domain_edge(
    edge: &super::model::Edge,
) -> Result<neural_stream_memory_ir_planner_core::DependencyEdge, super::model::Error> {
    Ok(neural_stream_memory_ir_planner_core::DependencyEdge {
        source: neural_stream_memory_ir_contracts_core::ArtifactId::parse(edge.source.clone())?,
        target: neural_stream_memory_ir_contracts_core::ArtifactId::parse(edge.target.clone())?,
        relation: relation_kind(&edge.relation)?,
        provenance: provenance_kind(&edge.provenance)?,
    })
}

pub(super) fn relation_kind(
    value: &str,
) -> Result<neural_stream_memory_ir_planner_core::RelationKind, super::model::Error> {
    match value {
        "derived_from" => Ok(neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom),
        "supports" => Ok(neural_stream_memory_ir_planner_core::RelationKind::Supports),
        "contradicts" => Ok(neural_stream_memory_ir_planner_core::RelationKind::Contradicts),
        "supersedes" => Ok(neural_stream_memory_ir_planner_core::RelationKind::Supersedes),
        other => Err(super::model::Error::UnknownRelation(other.to_string())),
    }
}

pub(super) fn provenance_kind(
    value: &str,
) -> Result<neural_stream_memory_ir_planner_core::EdgeProvenance, super::model::Error> {
    match value {
        "declared" => Ok(neural_stream_memory_ir_planner_core::EdgeProvenance::Declared),
        "inferred" => Ok(neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred),
        other => Err(super::model::Error::UnknownProvenance(other.to_string())),
    }
}

fn closure(step: neural_stream_memory_ir_planner_core::InvalidationStep) -> super::model::Closure {
    super::model::Closure {
        artifact_id: step.artifact_id.as_str().to_string(),
        distance: step.distance,
        outcome: outcome(step.outcome).to_string(),
        triggers: step.triggers.into_iter().map(trigger).collect(),
    }
}

fn trigger(
    value: neural_stream_memory_ir_planner_core::InvalidationTrigger,
) -> super::model::Trigger {
    super::model::Trigger {
        from: value.from.as_str().to_string(),
        relation: relation(value.relation).to_string(),
        provenance: provenance(value.provenance).to_string(),
    }
}

const fn outcome(value: neural_stream_memory_ir_planner_core::InvalidationOutcome) -> &'static str {
    match value {
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Reevaluate => "re-evaluate",
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Taint => "taint",
        neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable => "disable",
    }
}

const fn relation(value: neural_stream_memory_ir_planner_core::RelationKind) -> &'static str {
    match value {
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom => "derived_from",
        neural_stream_memory_ir_planner_core::RelationKind::Supports => "supports",
        neural_stream_memory_ir_planner_core::RelationKind::Contradicts => "contradicts",
        neural_stream_memory_ir_planner_core::RelationKind::Supersedes => "supersedes",
    }
}

const fn provenance(value: neural_stream_memory_ir_planner_core::EdgeProvenance) -> &'static str {
    match value {
        neural_stream_memory_ir_planner_core::EdgeProvenance::Declared => "declared",
        neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred => "inferred",
    }
}
