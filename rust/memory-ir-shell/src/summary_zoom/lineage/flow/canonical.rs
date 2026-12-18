//! Canonical packed candidate and manifest atomic-write binding.

pub(super) fn write(
    request: &crate::ingestion::AdmissionRequest,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<crate::commit::CanonicalWrite, super::super::model::Error> {
    let packed = crate::kamacite::families::canonical_payload(&request.command.payload)
        .map_err(super::super::model::Error::Payload)?;
    if !super::super::codec::payload_references(&packed.value, candidate) {
        return Err(super::super::model::Error::Binding);
    }
    if let Some(generation) = &candidate.generation {
        super::super::super::generation::verify_record(candidate, generation)?;
        if packed.value.content.as_bytes() != generation.output {
            return Err(super::super::model::Error::Binding);
        }
    }
    let manifest = super::super::codec::canonical_manifest(candidate)?;
    if super::super::codec::digest(&packed.canonical_preserves) != candidate.content
        || super::super::codec::digest(&manifest) != candidate.manifest
    {
        return Err(super::super::model::Error::Binding);
    }
    if request.command.content_identity != candidate.content
        || request.command.provenance_identity != candidate.manifest
    {
        return Err(super::super::model::Error::Binding);
    }
    if request.command.payload.attachment_identity() != Some(candidate.manifest)
        || request.command.provenance != candidate.children
    {
        return Err(super::super::model::Error::Binding);
    }
    debug_assert_eq!(request.command.content_identity, candidate.content);
    debug_assert_eq!(request.command.provenance_identity, candidate.manifest);
    Ok(crate::commit::CanonicalWrite {
        artifact_id: request.command.artifact_id.clone(),
        content_identity: candidate.content,
        content: packed.canonical_preserves,
        manifest_identity: candidate.manifest,
        manifest,
        role: request.command.role,
        source_role: request.command.source.role,
        admission_identity: request.command.admission_identity,
    })
}
