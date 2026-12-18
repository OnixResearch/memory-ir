//! Recheck canonical source-to-summary lineage before exporting any bytes.

pub(super) fn leaf(value: &str) -> Result<(), super::Error> {
    if value.is_empty() || value.len() > 100 {
        return Err(super::Error::Invalid);
    }
    let is_safe_bytes = value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if !is_safe_bytes || value.starts_with('.') || value.contains("..") {
        return Err(super::Error::Invalid);
    }
    Ok(())
}

fn verify_generation(
    fixture: &super::Fixture<'_>,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    payload: &crate::kamacite::families::PayloadWire,
) -> Result<(), super::Error> {
    let Some(generation) = &candidate.generation else {
        return Ok(());
    };
    super::super::generation::verify_record(candidate, generation)
        .map_err(|_| super::Error::Invalid)?;
    let is_exact_output = payload.content.as_bytes() == generation.output;
    if !is_exact_output {
        return Err(super::Error::Invalid);
    }
    let children: Vec<&[u8]> = fixture
        .sources
        .iter()
        .zip(&candidate.leaves)
        .map(|(source, leaf)| {
            let start = usize::try_from(leaf.start_bytes).map_err(|_| super::Error::Invalid)?;
            let end = usize::try_from(leaf.end_bytes).map_err(|_| super::Error::Invalid)?;
            source.bytes.get(start..end).ok_or(super::Error::Invalid)
        })
        .collect::<Result<_, _>>()?;
    let rendered = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &generation.template,
        &children,
    )
    .map_err(|_| super::Error::Invalid)?;
    let is_exact_rendered = rendered == generation.rendered_input;
    if !is_exact_rendered {
        return Err(super::Error::Invalid);
    }
    debug_assert!(is_exact_output);
    debug_assert!(is_exact_rendered);
    Ok(())
}

pub(super) fn lineage(fixture: &super::Fixture<'_>) -> Result<(), super::Error> {
    let candidate = super::super::lineage::codec::decode_manifest(
        fixture.manifest.bytes,
        fixture.summary.facts.content_identity,
    )
    .map_err(|_| super::Error::Invalid)?;
    neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate)
        .map_err(|_| super::Error::Invalid)?;
    if candidate.manifest != fixture.manifest.facts.content_identity
        || candidate.leaves.len() != fixture.sources.len()
    {
        return Err(super::Error::Invalid);
    }
    debug_assert_eq!(candidate.manifest, fixture.manifest.facts.content_identity);
    debug_assert_eq!(candidate.leaves.len(), fixture.sources.len());
    let payload = super::super::lineage::codec::decode_payload(fixture.summary.bytes, &candidate)
        .map_err(|_| super::Error::Invalid)?;
    for (source, leaf) in fixture.sources.iter().zip(&candidate.leaves) {
        let start = usize::try_from(leaf.start_bytes).map_err(|_| super::Error::Invalid)?;
        let end = usize::try_from(leaf.end_bytes).map_err(|_| super::Error::Invalid)?;
        let span = source.bytes.get(start..end).ok_or(super::Error::Invalid)?;
        if source.facts.content_identity != leaf.source {
            return Err(super::Error::Invalid);
        }
        if super::identity(source.bytes) != leaf.source {
            return Err(super::Error::Invalid);
        }
        if super::super::lineage::leaf_identity(
            leaf.source,
            super::super::lineage::ByteRange {
                start_bytes: leaf.start_bytes,
                end_bytes: leaf.end_bytes,
            },
            span,
        ) != leaf.child
        {
            return Err(super::Error::Invalid);
        }
    }
    verify_generation(fixture, &candidate, &payload)
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
