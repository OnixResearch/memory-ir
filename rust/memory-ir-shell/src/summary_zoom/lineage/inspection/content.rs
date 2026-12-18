//! Canonical committed candidate payload and manifest readback.

pub(crate) fn verified_read(
    observed: &super::super::model::ContentObservation<'_>,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::super::model::Error> {
    if observed.artifact_id != record.artifact_id {
        return Err(super::super::model::Error::Content);
    }
    if observed.content_identity != record.content_identity
        || super::super::codec::digest(observed.content) != record.content_identity
    {
        return Err(super::super::model::Error::Content);
    }
    if super::super::codec::digest(observed.manifest) != observed.manifest_identity {
        return Err(super::super::model::Error::Content);
    }
    debug_assert_eq!(
        super::super::codec::digest(observed.manifest),
        observed.manifest_identity
    );
    let candidate =
        super::super::codec::decode_manifest(observed.manifest, record.content_identity)?;
    neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate)
        .map_err(super::super::model::Error::Lineage)?;
    super::super::receipt::validate(observed, &candidate)?;
    let payload = super::super::codec::decode_payload(observed.content, &candidate)?;
    if observed.role != neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary {
        return Err(super::super::model::Error::Binding);
    }
    if observed.source_role != neural_stream_memory_ir_core::admission::SourceRole::Model
        || observed.admission_identity.digest_bytes() == [0; 32]
        || observed.epoch.content_identity().digest_bytes() == [0; 32]
    {
        return Err(super::super::model::Error::Binding);
    }
    if let Some(generation) = &candidate.generation {
        super::super::super::generation::verify_record(&candidate, generation)?;
        if payload.content.as_bytes() != generation.output {
            return Err(super::super::model::Error::Binding);
        }
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests;
