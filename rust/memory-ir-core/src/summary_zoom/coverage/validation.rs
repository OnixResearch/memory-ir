/// Validate every group against its exact children; intervals alone prove nothing.
/// Every leaf names a present child and source over a non-empty byte span.
pub fn validate_nodes(nodes: &[super::Node], roots: &[u32]) -> Result<(), super::Error> {
    let mut seen = alloc::vec::Vec::with_capacity(nodes.len());
    seen.resize(nodes.len(), false);
    for (index, node) in nodes.iter().enumerate() {
        if let Some(leaf) = &node.leaf {
            if !node.children.is_empty()
                || node.from != leaf.chronology
                || node.until != leaf.chronology
                || !is_leaf_present(leaf)
            {
                return Err(super::Error::Coverage);
            }
        } else {
            if node.children.len() < 2 {
                return Err(super::Error::Coverage);
            }
            let mut first = None;
            let mut last = None;
            let mut last_until = None;
            for child in &node.children {
                let position = usize::try_from(*child).map_err(|_| super::Error::Coverage)?;
                let item = nodes
                    .get(position)
                    .filter(|_| position < index && !seen[position])
                    .ok_or(super::Error::Coverage)?;
                debug_assert!(item.from <= item.until);
                let key = first_key(nodes, position)?;
                if last.is_some_and(|prior| prior > key)
                    || last_until.is_some_and(|prior| prior > item.from)
                {
                    return Err(super::Error::Coverage);
                }
                first.get_or_insert(item.from);
                last = Some(key);
                last_until = Some(item.until);
                seen[position] = true;
            }
            if first != Some(node.from) || last_until != Some(node.until) {
                return Err(super::Error::Coverage);
            }
        }
    }
    let mut last = None;
    let mut last_until = None;
    for root in roots {
        let position = usize::try_from(*root).map_err(|_| super::Error::Coverage)?;
        let item = nodes
            .get(position)
            .filter(|_| !seen[position])
            .ok_or(super::Error::Coverage)?;
        let key = first_key(nodes, position)?;
        if last.is_some_and(|prior| prior > key)
            || last_until.is_some_and(|prior| prior > item.from)
        {
            return Err(super::Error::Coverage);
        }
        last = Some(key);
        last_until = Some(item.until);
        seen[position] = true;
    }
    if seen.iter().any(|is_seen| !is_seen) {
        return Err(super::Error::Coverage);
    }
    debug_assert!(seen.iter().all(|is_seen| *is_seen));
    Ok(())
}

/// A raw leaf names a present child and source over a non-empty half-open span.
fn is_leaf_present(leaf: &crate::summary_zoom::RawLeaf) -> bool {
    leaf.child.digest_bytes() != [0; 32]
        && leaf.source.digest_bytes() != [0; 32]
        && leaf.start_bytes < leaf.end_bytes
}

/// Every compared fact of a covered leaf: chronology, source, child and span.
type LeafKey = (
    i64,
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    u64,
    u64,
);

fn leaf_key(leaf: &crate::summary_zoom::RawLeaf) -> LeafKey {
    (
        leaf.chronology,
        leaf.source,
        leaf.child,
        leaf.start_bytes,
        leaf.end_bytes,
    )
}

fn first_key(
    nodes: &[super::Node],
    mut position: usize,
) -> Result<(i64, neural_stream_memory_ir_contracts_core::ContentIdentity), super::Error> {
    for _ in 0..nodes.len() {
        let node = nodes.get(position).ok_or(super::Error::Coverage)?;
        if let Some(leaf) = &node.leaf {
            return Ok((leaf.chronology, leaf.source));
        }
        position = usize::try_from(*node.children.first().ok_or(super::Error::Coverage)?)
            .map_err(|_| super::Error::Coverage)?;
    }
    Err(super::Error::Coverage)
}

/// Check a plan's tree with its restricted audit exclusions: every node passes
/// [`validate_nodes`], no group interval contains a located excluded member, and
/// no two leaves name one child. Visibility and manifest validation share it.
pub(super) fn validate_plan(
    nodes: &[super::Node],
    roots: &[u32],
    exclusions: &[super::Exclusion],
) -> Result<(), super::Error> {
    validate_nodes(nodes, roots)?;
    // A group certifies only the members it was built from, and the producer
    // never groups over a page member it excluded. An interval that contains
    // one of those would claim coverage of something never inspected.
    let spans_excluded = nodes.iter().any(|node| {
        node.leaf.is_none()
            && exclusions.iter().any(|excluded| {
                excluded
                    .chronology
                    .is_some_and(|time| node.from <= time && time <= node.until)
            })
    });
    let mut children = alloc::collections::BTreeSet::new();
    let is_child_unique = nodes
        .iter()
        .filter_map(|node| node.leaf.as_ref())
        .all(|leaf| children.insert(leaf.child));
    if spans_excluded || !is_child_unique {
        return Err(super::Error::Coverage);
    }
    Ok(())
}

/// Compare the declared tree against an independent authoritative page manifest.
/// Every page member is listed once and must be covered once, by a leaf equal
/// to its manifest leaf including the byte span, or named in restricted audit;
/// an excluded member's verified leaf keeps its own chronology, and an
/// incomplete scan cannot certify a grouped interval.
pub fn validate_manifest(
    nodes: &[super::Node],
    roots: &[u32],
    manifest: &[super::Input],
    exclusions: &[super::Exclusion],
    is_query_complete: bool,
) -> Result<(), super::Error> {
    validate_plan(nodes, roots, exclusions)?;
    if !is_query_complete && nodes.iter().any(|node| node.leaf.is_none()) {
        return Err(super::Error::Coverage);
    }
    let covered: alloc::collections::BTreeSet<_> = nodes
        .iter()
        .filter_map(|node| node.leaf.as_ref())
        .map(|leaf| leaf.child)
        .collect();
    let mut members = alloc::collections::BTreeSet::new();
    let mut expected_covered = alloc::vec::Vec::with_capacity(manifest.len());
    for input in manifest {
        if !members.insert(&input.artifact) {
            return Err(super::Error::Coverage);
        }
        if input
            .leaf
            .as_ref()
            .is_some_and(|leaf| !is_leaf_present(leaf))
        {
            return Err(super::Error::Coverage);
        }
        let mut matching = exclusions
            .iter()
            .filter(|item| item.artifact == input.artifact);
        let excluded = matching.next();
        if matching.next().is_some() {
            return Err(super::Error::Coverage);
        }
        match (&input.leaf, excluded) {
            (Some(leaf), None) => expected_covered.push(leaf_key(leaf)),
            // An excluded member with a verified leaf is recorded at that leaf's
            // own chronology, so validate_plan's interval check saw where it lies.
            (Some(leaf), Some(item))
                if item.chronology == Some(leaf.chronology) && !covered.contains(&leaf.child) => {}
            (None, Some(_)) => {}
            _ => return Err(super::Error::Coverage),
        }
    }
    let mut actual: alloc::vec::Vec<_> = nodes
        .iter()
        .filter_map(|node| node.leaf.as_ref())
        .map(leaf_key)
        .collect();
    expected_covered.sort_unstable();
    actual.sort_unstable();
    if expected_covered != actual {
        return Err(super::Error::Coverage);
    }
    debug_assert!(actual.windows(2).all(|pair| pair[0] != pair[1]));
    debug_assert!(expected_covered
        .iter()
        .all(|(_, _, child, _, _)| covered.contains(child)));
    Ok(())
}

/// Bind a structural group only to a separately inspected, admitted and
/// content-verified candidate. This cannot manufacture candidate bytes.
/// The candidate must first pass the structural validation zoom planning uses.
pub fn bind_candidate(
    plan: &super::Plan,
    group_index: u32,
    candidate: &crate::summary_zoom::Candidate,
) -> Result<(), super::Error> {
    crate::summary_zoom::validate_structure(candidate).map_err(|_| super::Error::Coverage)?;
    validate_nodes(&plan.nodes, &plan.roots)?;
    if plan.query_truncated || plan.truncated {
        return Err(super::Error::Coverage);
    }
    if plan
        .exclusions
        .iter()
        .any(|excluded| excluded.chronology.is_none())
    {
        return Err(super::Error::Coverage);
    }
    // The immutable candidate names the original source epoch and generation
    // decision. Current read authority can rotate; the shell freshly admits
    // both the original source snapshot and this read-time projection.
    if candidate.policy != plan.policy {
        return Err(super::Error::Coverage);
    }
    let group = node_at(&plan.nodes, group_index)?;
    if group.leaf.is_some() || group.children.len() < 2 {
        return Err(super::Error::Coverage);
    }
    if candidate.from != group.from || candidate.until != group.until {
        return Err(super::Error::Coverage);
    }
    let mut pending = alloc::vec::Vec::with_capacity(plan.nodes.len());
    pending.extend(group.children.iter().rev().copied());
    let mut index = 0;
    while let Some(child_index) = pending.pop() {
        let child = node_at(&plan.nodes, child_index)?;
        if let Some(leaf) = &child.leaf {
            if candidate.leaves.get(index) != Some(leaf)
                || candidate.children.get(index) != Some(&leaf.child)
            {
                return Err(super::Error::Coverage);
            }
            index += 1;
        } else {
            pending.extend(child.children.iter().rev().copied());
        }
    }
    if index != candidate.leaves.len() || index != candidate.children.len() {
        return Err(super::Error::Coverage);
    }
    // Explicitly excluded page members inside the interval are never silent coverage.
    if plan.exclusions.iter().any(|excluded| {
        excluded
            .chronology
            .is_some_and(|time| group.from <= time && time <= group.until)
    }) {
        return Err(super::Error::Coverage);
    }
    debug_assert!(candidate
        .leaves
        .iter()
        .zip(&candidate.children)
        .all(|(leaf, child)| leaf.child == *child));
    debug_assert!(candidate
        .leaves
        .iter()
        .all(|leaf| group.from <= leaf.chronology && leaf.chronology <= group.until));
    Ok(())
}

fn node_at(nodes: &[super::Node], index: u32) -> Result<&super::Node, super::Error> {
    let position = usize::try_from(index).map_err(|_| super::Error::Coverage)?;
    nodes.get(position).ok_or(super::Error::Coverage)
}
