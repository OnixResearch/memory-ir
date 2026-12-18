use super::*;
use neural_stream_memory_ir_contracts_core::ContentIdentity;
use neural_stream_memory_ir_query_core::query::{Record, Request};
use neural_stream_memory_ir_shell::summary_zoom::custody::{
    Capture, CaptureRequest, Error, Placement,
};
use neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection;

fn digest(bytes: &[u8]) -> ContentIdentity {
    ContentIdentity::from_digest(*blake3::hash(bytes).as_bytes())
}

fn artifact(name: &str) -> TestResult<neural_stream_memory_ir_contracts_core::ArtifactId> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
        .map_err(|_| "capture test artifact")
}

fn node_record(name: &str, content: ContentIdentity, request: &Request) -> TestResult<Record> {
    Ok(Record {
        artifact_id: artifact(name)?,
        content_identity: content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
        scope: request.filters.scope.clone(),
        valid_time: request.filters.valid_time,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        sensitivity: request.filters.sensitivity_ceiling,
        available_fields: request.filters.fields.clone(),
    })
}

fn source_record(original: &Record, name: &str, content: ContentIdentity) -> TestResult<Record> {
    let mut record = original.clone();
    record.artifact_id = artifact(name)?;
    record.content_identity = content;
    Ok(record)
}

fn after_inspection(host: &super::super::super::super::ingestion_support::TestHost) -> u32 {
    u32::try_from(host.query_epochs.len())
        .expect("bounded test query count")
        .saturating_add(2)
}

fn run_capture(
    host: &mut super::super::super::super::ingestion_support::TestHost,
    node: Request,
    source: Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    placement: &Placement,
) -> TestResult<(Result<Capture, Error>, usize, usize)> {
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = FreshWrite::new();
    let result = neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
        &mut store,
        host,
        CaptureRequest {
            node: SourceSelection {
                request: node,
                policy,
            },
            source: SourceSelection {
                request: source,
                policy,
            },
            artifact,
            current: authority(),
        },
        placement,
        &mut writer,
    );
    let file_count = std::fs::read_dir(&root.0)
        .map_err(|_| "capture output listing")?
        .count();
    Ok((result, writer.calls, file_count))
}

// Incomplete candidate-node and source pages must stop before second source reads.
#[test]
fn refuses_truncated_candidate_and_source_pages_before_more_source_reads() -> TestResult<()> {
    {
        let (mut host, mut node, source, policy, candidate_artifact) = super::super::published()?;
        let placement = super::placement(&host)?;
        let candidate_content = host.canonical[0].1.content_identity();
        host.extra_scan_records.push(node_record(
            "zzzz-candidate-decoy",
            candidate_content,
            &node,
        )?);
        host.extra_scan_records_after = Some(after_inspection(&host));
        node.bounds.page_items = 1;
        let reads_before = host.source_reads;
        let (result, writes, files) = run_capture(
            &mut host,
            node,
            source,
            policy,
            &candidate_artifact,
            &placement,
        )?;
        assert!(matches!(result, Err(Error::Unavailable)));
        assert_eq!(host.source_reads, reads_before + 2);
        assert_eq!(writes, 0);
        assert_eq!(files, 0);
    }
    {
        let (mut host, node, mut source, mut policy, candidate_artifact) =
            super::super::published()?;
        let placement = super::placement(&host)?;
        let mut decoy = host.source_records[0].clone();
        decoy.artifact_id = artifact("zzzz-source-decoy")?;
        decoy.content_identity = ContentIdentity::from_digest([u8::MAX; 32]);
        host.extra_scan_records.push(decoy);
        host.extra_scan_records_after = Some(after_inspection(&host));
        source.bounds.page_items = 2;
        policy.max_scan_items = 3;
        let reads_before = host.source_reads;
        let (result, writes, files) = run_capture(
            &mut host,
            node,
            source,
            policy,
            &candidate_artifact,
            &placement,
        )?;
        assert!(matches!(result, Err(Error::Unavailable)));
        assert_eq!(host.source_reads, reads_before + 2);
        assert_eq!(writes, 0);
        assert_eq!(files, 0);
    }
    Ok(())
}

// Candidate-page membership must be exact before source bytes are read again.
#[test]
fn refuses_nonmatching_candidate_page_rows_before_second_source_reads() -> TestResult<()> {
    for (name, content_matches) in [("not-the-candidate", true), ("derived-note", false)] {
        let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
        let placement = super::placement(&host)?;
        let candidate_content = host.canonical[0].1.content_identity();
        let row = node_record(
            name,
            if content_matches {
                candidate_content
            } else {
                ContentIdentity::from_digest([0xA5; 32])
            },
            &node,
        )?;
        host.scan_replacement_after = Some(after_inspection(&host));
        host.scan_replacement_records.push(row);
        let reads_before = host.source_reads;
        let (result, writes, files) = run_capture(
            &mut host,
            node,
            source,
            policy,
            &candidate_artifact,
            &placement,
        )?;
        assert!(matches!(result, Err(Error::Unavailable)));
        assert_eq!(host.source_reads, reads_before + 2);
        assert_eq!(writes, 0);
        assert_eq!(files, 0);
    }
    Ok(())
}

// A second authoritative node scan must select the requested artifact, not a content alias.
#[test]
fn node_content_alias_with_another_artifact_is_not_read_as_the_candidate() -> TestResult<()> {
    let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let candidate_content = host.canonical[0].1.content_identity();
    host.extra_scan_records
        .push(node_record("aaa-content-alias", candidate_content, &node)?);
    host.extra_scan_records_after = Some(after_inspection(&host));
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(result.is_ok());
    assert_eq!(writes, 6);
    assert_eq!(files, 6);
    Ok(())
}

// A source-page set change between inspection and capture must not trigger more source reads.
#[test]
fn refuses_changed_source_page_before_reading_replacement_sources() -> TestResult<()> {
    let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let source_a = host.source_records[0].clone();
    let source_c = source_record(
        &host.source_records[1],
        "source-c",
        ContentIdentity::from_digest([0xE1; 32]),
    )?;
    host.scan_replacement_after = Some(after_inspection(&host));
    host.scan_replacement_records = vec![source_a, source_c.clone()];
    host.late_source_records
        .push((source_c, b"late immutable source".to_vec()));
    let reads_before = host.source_reads;
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(host.source_reads, reads_before + 2);
    assert_eq!(writes, 0);
    assert_eq!(files, 0);
    Ok(())
}

// A changed second source read must stop capture before the first private file write.
#[test]
fn refuses_changed_source_bytes_on_the_independent_capture_read() -> TestResult<()> {
    let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let reads_before = host.source_reads;
    host.source_bytes_mismatch_on_read = Some(reads_before + 3);
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(host.source_reads, reads_before + 3);
    assert_eq!(writes, 0);
    assert_eq!(files, 0);
    Ok(())
}

// Lineage inspection rejects source-epoch drift before capture's duplicate epoch check.
#[test]
fn source_epoch_drift_is_rejected_during_lineage_inspection() -> TestResult<()> {
    let (mut host, node, mut source, policy, candidate_artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let candidate_source_epoch = source.epoch;
    source.epoch = node.epoch;
    assert_ne!(source.epoch, candidate_source_epoch);
    host.expose_sources_at_node_epoch = true;
    let source_reads_before = host.source_reads;
    let content_reads_before = host.content_reads;
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(host.content_reads, content_reads_before + 1);
    assert_eq!(host.source_reads, source_reads_before);
    assert_eq!(writes, 0);
    assert_eq!(files, 0);
    Ok(())
}

// Independent readback must match the inspected manifest before publishing any copy.
#[test]
fn refuses_changed_manifest_on_the_independent_capture_read() -> TestResult<()> {
    let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
    let (sources, mut derived) = super::items(&host)?;
    let bad_manifest = b"not the admitted canonical manifest";
    derived.push(super::item(digest(bad_manifest), false));
    let placement = Placement::new(sources, derived, authority())
        .map_err(|_| "placement with wrong-manifest review")?;
    let reads_before = host.content_reads;
    host.read_manifest_override = Some(bad_manifest.to_vec());
    host.read_manifest_override_after = Some(reads_before + 1);
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(writes, 0);
    assert_eq!(files, 0);
    Ok(())
}

// Every copy must have a reviewed placement item before the first publication.
#[test]
fn preflights_all_placement_items_before_publishing_any_copy() -> TestResult<()> {
    let (mut host, node, source, policy, candidate_artifact) = super::super::published()?;
    let (sources, mut derived) = super::items(&host)?;
    let repository = serde_json::to_vec(
        host.repository_receipts
            .last()
            .ok_or("repository receipt")?,
    )
    .map_err(|_| "repository receipt encoding")?;
    let missing = digest(&repository);
    derived.retain(|item| item.content_identity != missing);
    let placement = Placement::new(sources, derived, authority())
        .map_err(|_| "placement without repository receipt")?;
    let (result, writes, files) = run_capture(
        &mut host,
        node,
        source,
        policy,
        &candidate_artifact,
        &placement,
    )?;
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(writes, 0);
    assert_eq!(files, 0);
    Ok(())
}
