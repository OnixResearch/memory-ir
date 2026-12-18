//! Actual two-child model-input graph, independently witnessed from raw lineage.

/// Reject a withdrawn or substituted generated child even when its original
/// raw source descendants remain byte-for-byte current.
pub fn require_generated_lineage(
    snapshot: &super::Snapshot,
    candidate: &neural_stream_memory_ir_contracts_core::ArtifactId,
    inputs: &[super::BoundSource],
) -> Result<(), super::Error> {
    super::validate(snapshot, snapshot.epoch)?;
    if inputs.len() != 2 {
        return Err(super::Error::Graph);
    }
    let witness = snapshot
        .generated_witnesses
        .iter()
        .find(|entry| entry.dependent == *candidate)
        .ok_or(super::Error::Graph)?;
    if witness.children.len() != inputs.len()
        || witness
            .children
            .iter()
            .zip(inputs)
            .any(|(child, input)| child != &input.artifact)
        || inputs.iter().any(|input| {
            !snapshot.versions.iter().any(|version| {
                version.artifact == input.artifact
                    && version.content == input.content
                    && matches!(
                        version.kind,
                        super::VersionKind::Source | super::VersionKind::Candidate
                    )
            })
        })
    {
        return Err(super::Error::Graph);
    }
    debug_assert_eq!(witness.children.len(), 2);
    debug_assert!(witness
        .children
        .iter()
        .zip(inputs)
        .all(|(child, input)| child == &input.artifact));
    super::require_current(snapshot, snapshot.epoch, inputs)
}
