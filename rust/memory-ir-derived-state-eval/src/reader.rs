//! The deterministic answer model: what one gathered context lets the system
//! under test answer.
//!
//! A stored artifact holds in a context exactly when the context retrieved it,
//! with the value the repository stores; stored state is trusted, never
//! re-derived. A computed state is derived at question time by the shared rule
//! from whatever the context holds.

/// The state of every artifact as one context lets the reader see it.
pub(crate) fn context_states(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    repository: &crate::replay::Repository,
    context: &alloc::collections::BTreeSet<usize>,
) -> alloc::vec::Vec<Option<&'static str>> {
    let artifacts = history.scenario.artifacts;
    let mut states = alloc::vec![None; artifacts.len()];
    for &index in &step.order {
        let state = if matches!(artifacts[index].kind, crate::fixture::Kind::Computed(_)) {
            crate::rules::derive(artifacts, &step.edges, index, false, &|source| {
                states[source]
            })
            .ok()
            .map(|derived| derived.value)
        } else if context.contains(&index) {
            repository.value(index)
        } else {
            None
        };
        states[index] = state;
    }
    states
}

/// The active stored artifacts a question gathers along its derivation:
/// everything reachable backwards from `start` through the inputs a computed
/// state's rule names and the provenance the query core returned for stored
/// artifacts, whatever their status.
pub(crate) fn gather(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    lookup: &alloc::collections::BTreeMap<usize, crate::surfaces::Recorded>,
    start: &[usize],
) -> alloc::collections::BTreeSet<usize> {
    let mut seen = alloc::collections::BTreeSet::new();
    let mut pending = start.to_vec();
    while let Some(index) = pending.pop() {
        if !seen.insert(index) {
            continue;
        }
        if matches!(
            history.artifact(index).kind,
            crate::fixture::Kind::Computed(_)
        ) {
            // A computed state is never stored, so no query returns it; its
            // rule names its inputs.
            pending.extend(
                step.edges
                    .iter()
                    .filter(|edge| edge.target == index)
                    .map(|edge| edge.source),
            );
        } else if let Some(recorded) = lookup.get(&index) {
            pending.extend(recorded.sources.iter().copied());
        }
    }
    seen.into_iter()
        .filter(|index| {
            lookup.get(index).is_some_and(|recorded| {
                recorded.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
            })
        })
        .collect()
}
