//! The one rule implementation shared by gold, replay, and the reader.
//!
//! Each caller supplies a view: whether a record is present, and the state of
//! every source. Gold supplies holding states, the replay supplies the
//! repository's active states, and the reader supplies what one context holds.

/// A holding artifact and the inputs its derivation used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Derived {
    pub(crate) value: &'static str,
    /// Positive premises: `DerivedFrom` inputs or the selected claim, then the
    /// holding supports when the artifact requires support.
    pub(crate) premises: alloc::vec::Vec<usize>,
}

/// Why an artifact does not hold in a view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    /// A record that is not present in the view.
    Absent,
    /// A holding `Supersedes` source replaces it.
    Superseded,
    /// A holding `Contradicts` source defeats it.
    Contradicted,
    /// Fewer holding `Supports` sources than its minimum.
    Unsupported,
    /// A derived state without inputs, or with an input that does not hold.
    MissingInput,
    /// A resolution with no holding claim or a tie for the greatest support.
    NoSelection,
}

pub(crate) fn derive(
    artifacts: &[crate::fixture::Artifact],
    edges: &alloc::collections::BTreeSet<crate::history::Link>,
    index: usize,
    is_present: bool,
    state: &dyn Fn(usize) -> Option<&'static str>,
) -> Result<Derived, Refusal> {
    let artifact = &artifacts[index];
    if matches!(artifact.kind, crate::fixture::Kind::Record(_)) && !is_present {
        return Err(Refusal::Absent);
    }
    let holds = |source: &usize| state(*source).is_some();
    if sources(
        edges,
        index,
        neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
    )
    .any(|source| holds(&source))
    {
        return Err(Refusal::Superseded);
    }
    if sources(
        edges,
        index,
        neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
    )
    .any(|source| holds(&source))
    {
        return Err(Refusal::Contradicted);
    }
    let support = holding_support(edges, index, state);
    if support.len() < usize::from(artifact.minimum_support) {
        return Err(Refusal::Unsupported);
    }
    let (value, mut premises) = match artifact.kind {
        crate::fixture::Kind::Record(value) => (value, alloc::vec::Vec::new()),
        crate::fixture::Kind::Materialized(value) | crate::fixture::Kind::Computed(value) => {
            let inputs: alloc::vec::Vec<usize> = sources(
                edges,
                index,
                neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
            )
            .collect();
            if inputs.is_empty() || !inputs.iter().all(holds) {
                return Err(Refusal::MissingInput);
            }
            (value, inputs)
        }
        crate::fixture::Kind::Resolution => {
            let (claim, value) = select(edges, index, state)?;
            (value, alloc::vec![claim])
        }
    };
    if artifact.minimum_support > 0 {
        premises.extend(support);
    }
    Ok(Derived { value, premises })
}

/// The claim with the strictly greatest number of holding supports among a
/// resolution's holding `DerivedFrom` claims, as the conflict policy selects.
fn select(
    edges: &alloc::collections::BTreeSet<crate::history::Link>,
    resolution: usize,
    state: &dyn Fn(usize) -> Option<&'static str>,
) -> Result<(usize, &'static str), Refusal> {
    let mut best: Option<(usize, usize, &'static str)> = None;
    let mut is_tied = false;
    for claim in sources(
        edges,
        resolution,
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
    ) {
        let Some(value) = state(claim) else {
            continue;
        };
        let support = holding_support(edges, claim, state).len();
        match best {
            Some((top, _, _)) if support < top => {}
            Some((top, _, _)) if support == top => is_tied = true,
            _ => {
                best = Some((support, claim, value));
                is_tied = false;
            }
        }
    }
    match best {
        Some((_, claim, value)) if !is_tied => Ok((claim, value)),
        _ => Err(Refusal::NoSelection),
    }
}

/// Distinct holding sources of `Supports` edges into `target`, ascending.
fn holding_support(
    edges: &alloc::collections::BTreeSet<crate::history::Link>,
    target: usize,
    state: &dyn Fn(usize) -> Option<&'static str>,
) -> alloc::vec::Vec<usize> {
    let mut support: alloc::vec::Vec<usize> = sources(
        edges,
        target,
        neural_stream_memory_ir_planner_core::RelationKind::Supports,
    )
    .filter(|source| state(*source).is_some())
    .collect();
    support.sort_unstable();
    support.dedup();
    support
}

/// Sources of edges into `target` with one relation, in edge order.
pub(crate) fn sources(
    edges: &alloc::collections::BTreeSet<crate::history::Link>,
    target: usize,
    relation: neural_stream_memory_ir_planner_core::RelationKind,
) -> impl Iterator<Item = usize> + '_ {
    edges
        .iter()
        .filter(move |edge| edge.target == target && edge.relation == relation)
        .map(|edge| edge.source)
}

/// Targets of edges out of `source` with one relation, in edge order.
pub(crate) fn targets(
    edges: &alloc::collections::BTreeSet<crate::history::Link>,
    source: usize,
    relation: neural_stream_memory_ir_planner_core::RelationKind,
) -> alloc::vec::Vec<usize> {
    edges
        .iter()
        .filter(|edge| edge.source == source && edge.relation == relation)
        .map(|edge| edge.target)
        .collect()
}
