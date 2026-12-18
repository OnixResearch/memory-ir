// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn mismatched_repository_parent_cannot_commit() -> Result<(), &'static str> {
    let super::generation::PublishedPair {
        mut host,
        source,
        policy,
        second,
        ..
    } = super::generation::published_pair()?;
    let before = host.atomic_calls;
    let mut wrong_parent = second.clone();
    wrong_parent
        .generation
        .as_mut()
        .ok_or("record")?
        .repository_parent = super::super::support::epoch(2);
    wrong_parent.manifest = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(
            &neural_stream_memory_ir_shell::summary_zoom::lineage::canonical_manifest(
                &wrong_parent,
            )
            .map_err(|_| "manifest")?,
        )
        .as_bytes(),
    );
    let (_, forged_request, _, _, _) = super::fixture::sample()?;
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::lineage::admit(
            &mut host,
            forged_request,
            neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source,
                policy
            },
            &wrong_parent,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        )
        .is_err()
    );
    assert_eq!(host.atomic_calls, before);
    Ok(())
}

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn revoked_source_read_refuses_generated_readback() -> Result<(), &'static str> {
    let super::generation::PublishedPair {
        mut host,
        mut source,
        policy,
        ..
    } = super::generation::published_pair()?;
    source.authority.can_read = false;
    let reads_before = host.content_reads;
    assert!(
        super::helpers::inspect(
            &mut host,
            source,
            policy,
            super::super::support::epoch(22),
            "generated-a",
        )
        .is_err()
    );
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn altered_output_bytes_cannot_be_read_back() -> Result<(), &'static str> {
    let super::generation::PublishedPair {
        mut host,
        source,
        policy,
        second,
        ..
    } = super::generation::published_pair()?;
    let mut forged = second.clone();
    forged.generation.as_mut().ok_or("record")?.output[0] ^= 1;
    host.read_manifest_override = Some(
        neural_stream_memory_ir_shell::summary_zoom::lineage::canonical_manifest(&forged)
            .map_err(|_| "forge manifest")?,
    );
    let reads_before = host.source_reads;
    assert!(
        super::helpers::inspect(
            &mut host,
            source,
            policy,
            super::super::support::epoch(23),
            "generated-b",
        )
        .is_err()
    );
    assert_eq!(host.source_reads, reads_before);
    Ok(())
}

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn altered_rendered_input_cannot_be_read_back() -> Result<(), &'static str> {
    let super::generation::PublishedPair {
        mut host,
        source,
        policy,
        second,
        ..
    } = super::generation::published_pair()?;
    let mut forged = second.clone();
    forged
        .generation
        .as_mut()
        .ok_or("record")?
        .rendered_input
        .pop();
    host.read_manifest_override = Some(
        neural_stream_memory_ir_shell::summary_zoom::lineage::canonical_manifest(&forged)
            .map_err(|_| "forge rendered input")?,
    );
    let reads_before = host.source_reads;
    assert!(
        super::helpers::inspect(
            &mut host,
            source,
            policy,
            super::super::support::epoch(23),
            "generated-b",
        )
        .is_err()
    );
    assert_eq!(host.source_reads, reads_before);
    Ok(())
}

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn altered_input_manifest_cannot_be_read_back() -> Result<(), &'static str> {
    let super::generation::PublishedPair {
        mut host,
        source,
        policy,
        first,
        ..
    } = super::generation::published_pair()?;
    let mut forged = first.clone();
    forged
        .generation
        .as_mut()
        .ok_or("record")?
        .input_manifest_bytes
        .pop();
    host.read_manifest_override = Some(
        neural_stream_memory_ir_shell::summary_zoom::lineage::canonical_manifest(&forged)
            .map_err(|_| "forge input manifest")?,
    );
    let reads_before = host.source_reads;
    assert!(
        super::helpers::inspect(
            &mut host,
            source,
            policy,
            super::super::support::epoch(22),
            "generated-a",
        )
        .is_err()
    );
    assert_eq!(host.source_reads, reads_before);
    Ok(())
}
