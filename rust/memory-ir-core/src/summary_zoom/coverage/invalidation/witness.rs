//! Complete independently witnessed child relationships for derived versions.

pub(super) fn valid(
    snapshot: &super::Snapshot,
    known: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> bool {
    let has_missing_witness = snapshot.versions.iter().any(|version| {
        version.kind != super::VersionKind::Source
            && snapshot
                .witnesses
                .iter()
                .filter(|witness| witness.dependent == version.artifact)
                .count()
                != 1
    });
    let has_invalid_witness = snapshot.witnesses.iter().any(|witness| {
        !snapshot.versions.iter().any(|version| {
            version.artifact == witness.dependent && version.kind != super::VersionKind::Source
        }) || witness.children.is_empty()
            || witness.children.len() > 64
            || witness.children.iter().enumerate().any(|(index, child)| {
                !known.contains(child) || witness.children[..index].contains(child)
            })
            || snapshot
                .lineages
                .iter()
                .filter(|edge| edge.dependent == witness.dependent)
                .count()
                != witness.children.len()
            || witness.children.iter().any(|child| {
                !snapshot
                    .lineages
                    .iter()
                    .any(|edge| edge.child == *child && edge.dependent == witness.dependent)
            })
    });
    if has_missing_witness || has_invalid_witness {
        return false;
    }
    debug_assert!(snapshot.witnesses.len() <= snapshot.versions.len());
    debug_assert!(snapshot.witnesses.iter().all(|w| w.children.len() <= 64));
    true
}

/// A separate complete two-child witness; raw witnesses remain exactly the
/// full original source roster regardless of intermediate summary nodes.
pub(super) fn valid_generated(
    snapshot: &super::Snapshot,
    known: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> bool {
    let is_duplicate = snapshot
        .generated_witnesses
        .iter()
        .enumerate()
        .any(|(index, item)| {
            snapshot.generated_witnesses[..index]
                .iter()
                .any(|prior| prior.dependent == item.dependent)
        });
    let is_invalid = snapshot.generated_witnesses.iter().any(|witness| {
        witness.children.len() != 2
            || witness.children[0] == witness.children[1]
            || !snapshot.versions.iter().any(|version| {
                version.artifact == witness.dependent
                    && version.kind == super::VersionKind::Candidate
            })
            || witness.children.iter().any(|child| !known.contains(child))
            || snapshot
                .generated_lineages
                .iter()
                .filter(|edge| edge.dependent == witness.dependent)
                .count()
                != 2
            || witness.children.iter().any(|child| {
                !snapshot
                    .generated_lineages
                    .iter()
                    .any(|edge| edge.dependent == witness.dependent && edge.child == *child)
            })
    });
    let is_orphan_edge = snapshot.generated_lineages.iter().any(|edge| {
        edge.child == edge.dependent
            || !known.contains(&edge.child)
            || !snapshot
                .generated_witnesses
                .iter()
                .any(|witness| witness.dependent == edge.dependent)
    });
    if is_duplicate || is_invalid || is_orphan_edge {
        return false;
    }
    debug_assert!(snapshot.generated_witnesses.len() <= snapshot.versions.len());
    debug_assert_eq!(
        snapshot.generated_lineages.len(),
        snapshot.generated_witnesses.len().saturating_mul(2)
    );
    true
}
