use super::*;

/// Bind the stored candidate to the immutable E0 source witness before
/// accepting a typed stale result at the authoritative E1 epoch.
pub(super) fn require_expired_lineage(
    case: &Case,
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    artifact: &ArtifactId,
    predecessor: &ArtifactId,
) -> Result<(), Failure> {
    // The candidate node itself can remain Candidate; its source dependency
    // is the typed stale read against the complete immutable E0 roster.
    let witness = graph
        .witnesses
        .iter()
        .find(|witness| witness.dependent == *artifact)
        .ok_or(Failure::Invalid("E0 candidate source witness missing"))?;
    let sources = frozen_sources(case, witness)?;
    if !sources.iter().any(|source| &source.artifact == predecessor) {
        return Err(Failure::Invalid(
            "E0 candidate does not depend on stale predecessor",
        ));
    }
    neural_stream_memory_ir_core::summary_zoom::invalidation::require_candidate_lineage(
        graph, artifact, &sources,
    )
    .map_err(|_| Failure::Invalid("E0 candidate immutable source lineage unavailable"))?;
    match neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
        graph, e1, &sources,
    ) {
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale) => {}
        Ok(()) => {
            return Err(Failure::Invalid(
                "E0 summary sources remained current after E1",
            ));
        }
        Err(_) => {
            return Err(Failure::Invalid(
                "E0 source graph failed without typed stale invalidation",
            ));
        }
    }
    Ok(())
}

fn frozen_sources(
    case: &Case,
    witness: &neural_stream_memory_ir_core::summary_zoom::invalidation::Witness,
) -> Result<Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource>, Failure> {
    witness
        .children
        .iter()
        .map(|child| {
            let source = case
                .sources
                .iter()
                .take(4)
                .find(|source| source.id == child.as_str())
                .ok_or(Failure::Invalid(
                    "E0 candidate source outside frozen E0 roster",
                ))?;
            Ok(
                neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
                    artifact: child.clone(),
                    content: super::super::super::authority::identity_bytes(&source.bytes),
                },
            )
        })
        .collect()
}

pub(super) fn verify_supersession(
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    successor: &ArtifactId,
    predecessor: ArtifactId,
    predecessor_content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<ArtifactId, Failure> {
    graph
        .edges
        .iter()
        .find(|edge| {
            edge.source == *successor
                && edge.target == predecessor
                && edge.relation == neural_stream_memory_ir_planner_core::RelationKind::Supersedes
        })
        .ok_or(Failure::Invalid("slot 4 did not supersede E0 slot 2"))?;
    require_expired_predecessor(graph, e1, predecessor, predecessor_content)
}

fn require_expired_predecessor(
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    predecessor: ArtifactId,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<ArtifactId, Failure> {
    let bound = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: predecessor,
        content,
    };
    if !matches!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            graph,
            e1,
            std::slice::from_ref(&bound)
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
    ) {
        return Err(Failure::Invalid("E0 predecessor was not stale at E1"));
    }
    Ok(bound.artifact)
}
