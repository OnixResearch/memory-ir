pub(super) fn bundle(
    root_index: usize,
    edge_bound: Option<usize>,
    candidates: &[super::model::Candidate],
    eligible: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
    selected: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> Option<alloc::vec::Vec<usize>> {
    let edge_bound = edge_bound?;
    let mut stack = alloc::vec::Vec::with_capacity(edge_bound);
    let mut visiting = alloc::collections::BTreeSet::new();
    let mut included = alloc::collections::BTreeSet::new();
    let mut ordered = alloc::vec::Vec::with_capacity(candidates.len());
    stack.push((root_index, false));
    while let Some((index, expanded)) = stack.pop() {
        let candidate = candidates.get(index)?;
        if selected.contains(&candidate.artifact_id) || included.contains(&index) {
            continue;
        }
        if expanded {
            visiting.remove(&index);
            included.insert(index);
            ordered.push(index);
            continue;
        }
        if !visiting.insert(index) {
            return None;
        }
        if stack.len() >= edge_bound {
            return None;
        }
        stack.push((index, true));
        let mut dependencies: alloc::vec::Vec<&neural_stream_memory_ir_contracts_core::ArtifactId> =
            alloc::vec::Vec::with_capacity(candidate.dependencies.len());
        dependencies.extend(candidate.dependencies.iter());
        dependencies.sort_unstable();
        for dependency in dependencies.into_iter().rev() {
            if selected.contains(dependency) {
                continue;
            }
            if !eligible.contains(dependency) {
                return None;
            }
            let dependency_index = candidates
                .iter()
                .position(|value| &value.artifact_id == dependency)?;
            if visiting.contains(&dependency_index) || stack.len() >= edge_bound {
                return None;
            }
            stack.push((dependency_index, false));
        }
    }
    Some(ordered)
}
