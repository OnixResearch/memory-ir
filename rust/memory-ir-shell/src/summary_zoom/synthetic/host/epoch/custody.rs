//! Persist a source-bound stale-denial effect only after E1 graph verification.

use super::*;

pub(super) struct StaleDenial<'a> {
    pub source_e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub candidate_artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub active_e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub successor: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub predecessor: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
}

pub(super) fn record_stale_denial(
    repository: &mut Repository,
    denial: StaleDenial<'_>,
) -> Result<(), Error> {
    let StaleDenial {
        source_e0,
        candidate_artifact,
        active_e1,
        successor,
        predecessor,
    } = denial;
    if !repository.config.temporal_control || repository.config.current_minute != 60 {
        return Err(Error::Invalid("stale denial repository state"));
    }
    if repository.active_epoch() != active_e1 || !repository.epoch_chain_verified(active_e1) {
        return Err(Error::Invalid("stale denial repository state"));
    }
    let published = repository
        .nodes
        .iter()
        .find(|node| &node.record.artifact_id == candidate_artifact)
        .ok_or(Error::Invalid("stale candidate not published"))?;
    if published.parent_epoch != source_e0
        || !persistence::receipts_match(repository, published)
        || !repository.view(active_e1).is_some_and(|view| {
            view.edges.iter().any(|edge| {
                edge.source == *successor
                    && edge.target == *predecessor
                    && edge.relation
                        == neural_stream_memory_ir_planner_core::RelationKind::Supersedes
            })
        })
    {
        return Err(Error::Invalid("stale denial graph or candidate changed"));
    }
    let observed_wall_unix_ns = super::super::super::clock::wall_unix_ns()
        .map_err(|_| Error::Invalid("stale denial wall clock unavailable"))?;
    if observed_wall_unix_ns < repository.last_wall_ns {
        return Err(Error::Invalid("stale denial wall clock reversed"));
    }
    let bytes = serde_json::to_vec(&serde_json::json!({
        "schema": "neural-stream.synthetic-stale-read-denial.v1",
        "invalidation": "stale",
        "source_e0": storage::hex(source_e0.content_identity()),
        "candidate_artifact": candidate_artifact.as_str(),
        "published_epoch": storage::hex(published.original_epoch.content_identity()),
        "active_e1": storage::hex(active_e1.content_identity()),
        "successor": successor.as_str(),
        "predecessor": predecessor.as_str(),
        "observed_wall_unix_ns": observed_wall_unix_ns,
    }))
    .map_err(|_| Error::Invalid("stale denial encoding"))?;
    repository.store.immutable("stale-denial", &bytes)?;
    if !repository.store.matches("stale-denial", &bytes)? {
        return Err(Error::Invalid("stale denial readback"));
    }
    repository.last_wall_ns = observed_wall_unix_ns;
    Ok(())
}
