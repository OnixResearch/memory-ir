//! Verified graph membership shared by source and generated-lineage checks.

/// Reject malformed graph channels before any derived overlap normalization.
pub(super) fn check_membership(snapshot: &super::Snapshot) -> Result<(), super::Error> {
    let known: alloc::collections::BTreeSet<_> = snapshot
        .versions
        .iter()
        .map(|v| v.artifact.clone())
        .collect();
    let unique: alloc::collections::BTreeSet<_> = snapshot.edges.iter().collect();
    let unique_lineages: alloc::collections::BTreeSet<_> = snapshot
        .lineages
        .iter()
        .map(|edge| (&edge.child, &edge.dependent))
        .collect();
    let unique_generated: alloc::collections::BTreeSet<_> = snapshot
        .generated_lineages
        .iter()
        .map(|edge| (&edge.child, &edge.dependent))
        .collect();
    let is_duplicate_nodes = known.len() != snapshot.versions.len();
    let is_duplicate_edges = unique.len() != snapshot.edges.len();
    let is_duplicate_lineages = unique_lineages.len() != snapshot.lineages.len();
    let has_duplicate_graph_facts = is_duplicate_nodes || is_duplicate_edges;
    let has_duplicate_child_facts =
        is_duplicate_lineages || unique_generated.len() != snapshot.generated_lineages.len();
    if has_duplicate_graph_facts || has_duplicate_child_facts {
        return Err(super::Error::Graph);
    }
    let is_invalid_content = snapshot
        .versions
        .iter()
        .any(|v| v.content.digest_bytes() == [0; 32]);
    if is_invalid_content {
        return Err(super::Error::Graph);
    }
    let is_unknown_edge_endpoint = snapshot
        .edges
        .iter()
        .any(|edge| !known.contains(&edge.source) || !known.contains(&edge.target));
    if is_unknown_edge_endpoint {
        return Err(super::Error::Graph);
    }
    let is_invalid_lineage = snapshot.lineages.iter().any(|edge| {
        let is_invalid_endpoint = edge.child == edge.dependent
            || !known.contains(&edge.child)
            || !known.contains(&edge.dependent);
        is_invalid_endpoint
            || snapshot.versions.iter().any(|version| {
                version.artifact == edge.dependent && version.kind == super::VersionKind::Source
            })
    });
    if is_invalid_lineage
        || !super::witness::valid(snapshot, &known)
        || !super::witness::valid_generated(snapshot, &known)
    {
        return Err(super::Error::Graph);
    }
    debug_assert_eq!(known.len(), snapshot.versions.len());
    debug_assert_eq!(unique_lineages.len(), snapshot.lineages.len());
    Ok(())
}
