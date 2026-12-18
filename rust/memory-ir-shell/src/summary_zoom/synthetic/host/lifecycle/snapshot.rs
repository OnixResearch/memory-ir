use super::*;

/// Durable transition binding graph identity and declared source additions
/// and supersessions; the full graph stays in the in-process epoch view.
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Transition {
    pub(super) parent: [u8; 32],
    pub(super) epoch: [u8; 32],
    pub(super) artifact_set: [u8; 32],
    pub(super) graph: [u8; 32],
    pub(super) statuses: [u8; 32],
    pub(super) cutoff_minute: i64,
    pub(super) wall_unix_ns: u128,
    pub(super) additions: Vec<(String, [u8; 32])>,
    pub(super) supersessions: Vec<(String, String)>,
}

/// Source bytes and the complete transition receipt precede pointer publication.
pub(super) fn publish_transition(
    store: &mut storage::Store,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    wire: &Transition,
    entries: &[(SourceEntry, Vec<u8>)],
) -> Result<(String, Vec<u8>), Error> {
    let bytes = serde_json::to_vec(wire).map_err(|_| Error::Invalid("synthetic epoch encoding"))?;
    for (entry, content) in entries {
        store.immutable(&entry.filename, content)?;
    }
    let filename = format!("transition-{}", storage::hex(next.content_identity()));
    store.immutable(&filename, &bytes)?;
    read_transition(store, &filename, &bytes, wire)?;
    store.replace("active", &wire.epoch)?;
    Ok((filename, bytes))
}

/// An immutable transition must decode and serialize to its exact stored bytes
/// before the active pointer changes.
pub(super) fn read_transition(
    store: &storage::Store,
    filename: &str,
    bytes: &[u8],
    wire: &Transition,
) -> Result<(), Error> {
    let checked: Transition = serde_json::from_slice(&store.read(filename)?)
        .map_err(|_| Error::Invalid("synthetic epoch readback"))?;
    if checked.epoch != wire.epoch
        || checked.parent != wire.parent
        || checked.wall_unix_ns != wire.wall_unix_ns
    {
        return Err(Error::Invalid("synthetic epoch readback"));
    }
    if serde_json::to_vec(&checked).map_err(|_| Error::Invalid("synthetic epoch readback"))?
        != bytes
    {
        return Err(Error::Invalid("synthetic epoch readback"));
    }
    Ok(())
}

/// Only newly supplied successor records can extend this epoch's complete graph.
pub(super) fn append_supersessions(
    records: &[neural_stream_memory_ir_query_core::query::Record],
    mut edges: Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
    declared: &[(
        neural_stream_memory_ir_contracts_core::ArtifactId,
        neural_stream_memory_ir_contracts_core::ArtifactId,
    )],
) -> Result<Vec<neural_stream_memory_ir_planner_core::DependencyEdge>, Error> {
    for (successor, predecessor) in declared {
        if !records.iter().any(|row| row.artifact_id == *successor) {
            return Err(Error::Invalid("supersession successor not in transition"));
        }
        edges.push(neural_stream_memory_ir_planner_core::DependencyEdge {
            source: successor.clone(),
            target: predecessor.clone(),
            relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        });
    }
    Ok(edges)
}

/// Reviewable pre-model E0 admission and E1 transition before any model call.
pub(super) fn is_temporally_capable(config: &Config) -> bool {
    config.temporal_control
        && config.initial_recorded_minute == 5
        && config.current_minute == 6
        && config.initial_epoch.parent().is_none()
}

pub(super) fn is_initial_graph_verified(host: &Repository) -> bool {
    host.initial_graph_receipt.as_ref().is_none_or(|bytes| {
        host.epochs.first().is_some_and(|view| {
            view.edges.len() == 1 && host.store.matches("initial-graph", bytes).unwrap_or(false)
        })
    })
}

pub(super) fn has_recorded_predecessor(
    host: &Repository,
    predecessor: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> bool {
    host.view(host.state.active_epoch.identity())
        .is_some_and(|view| {
            view.records.iter().any(|row| {
                &row.artifact_id == predecessor
                    && row.family
                        == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode
            })
        })
}

pub(super) fn write_effect_wall(
    host: &mut Repository,
    phase: &str,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Error> {
    let wall_ns = super::super::clock::wall_unix_ns()
        .map_err(|_| Error::Invalid("effect wall clock unavailable"))?;
    if wall_ns < host.last_wall_ns {
        return Err(Error::Invalid("observed effect wall clock reversed"));
    }
    let name = format!("wall-{phase}-{}", storage::hex(epoch.content_identity()));
    let exact = format!(
        "synthetic-observed-effect-v1\nphase={phase}\nsynthetic_minute={}\nwall_unix_ns={wall_ns}\nepoch={}\n",
        host.config.current_minute,
        storage::hex(epoch.content_identity()),
    );
    host.store.immutable(&name, exact.as_bytes())?;
    if !host.store.matches(&name, exact.as_bytes())? {
        return Err(Error::Invalid("effect wall-time readback"));
    }
    host.last_wall_ns = wall_ns;
    Ok(())
}
