pub(super) fn graph_versions(
    host: &super::super::super::ingestion_support::TestHost,
) -> Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Version> {
    host.source_records
        .iter()
        .map(
            |record| neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: record.artifact_id.clone(),
                content: record.content_identity,
                status: record.status,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
            },
        )
        .chain(host.canonical.iter().map(|(_, write)| {
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: write.artifact_id().clone(),
                content: write.content_identity(),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
            }
        }))
        .collect()
}

pub(super) fn newer_epoch(
    host: &mut super::super::super::ingestion_support::TestHost,
    node: &mut neural_stream_memory_ir_query_core::query::Request,
    source: &mut neural_stream_memory_ir_query_core::query::Request,
) -> super::super::fixture::TestResult<()> {
    let read_epoch = super::super::super::support::epoch(3);
    host.read_epoch = Some(read_epoch);
    host.read_epoch_sources = host.source_records.clone();
    let mut retracted = super::super::super::support::record("source-b", 1)?;
    retracted.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    host.read_epoch_sources.push(retracted);
    node.epoch = read_epoch;
    node.current_time = Some(130);
    source.current_time = Some(130);
    Ok(())
}

// r[verify summary_zoom.invalidation.one_child_is_retracted]
#[test]
fn newer_epoch_serves_unchanged_sibling_node_with_original_valid_receipt()
-> super::super::fixture::TestResult<()> {
    let (mut host, mut node, mut source, policy, artifact) =
        super::published_with(Some("source-a"))?;
    newer_epoch(&mut host, &mut node, &mut source)?;
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::request(node.clone(), source.clone(), policy, &artifact, None),
    )
    .map_err(|_| "newer sibling audit")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        epoch,
        spans,
        continuation: None,
    } = response
    else {
        return Err("unchanged sibling must remain readable");
    };
    assert_eq!(epoch, super::super::super::support::epoch(2));
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].bytes, b"alpha");
    assert_eq!(host.canonical[0].0, super::super::super::support::epoch(22));
    assert!(
        host.query_epochs
            .contains(&super::super::super::support::epoch(3))
    );
    let before_missing = host.source_reads;
    host.graph_missing_lineage = true;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(node.clone(), source.clone(), policy, &artifact, None),
        )
        .map_err(|_| "missing candidate lineage audit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before_missing);
    host.graph_missing_lineage = false;
    host.graph_lineages.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: host.read_epoch_sources[1].artifact_id.clone(),
            dependent: artifact.clone(),
        },
    );
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(node.clone(), source.clone(), policy, &artifact, None),
        )
        .map_err(|_| "invented candidate lineage audit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    host.graph_lineages.clear();
    Ok(())
}

#[test]
fn forged_epoch_receipt_denies_unchanged_sibling() -> super::super::fixture::TestResult<()> {
    let (mut host, mut node, mut source, policy, artifact) =
        super::published_with(Some("source-a"))?;
    newer_epoch(&mut host, &mut node, &mut source)?;
    let false_receipt = blake3::Hash::from_bytes(
        super::super::super::support::epoch(3)
            .content_identity()
            .digest_bytes(),
    )
    .to_hex()
    .to_string();
    host.repository_receipts[0].transition_epoch_blake3 = false_receipt;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(node, source, policy, &artifact, None),
        )
        .map_err(|_| "forged receipt audit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(())
}
