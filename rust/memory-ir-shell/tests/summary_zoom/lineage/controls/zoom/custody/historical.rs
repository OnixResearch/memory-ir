use super::*;

pub(crate) fn capture_with_cache(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &mut super::super::super::super::ingestion_support::TestHost,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    request: neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'_>,
) -> TestResult<()> {
    let mut writer = FreshWrite::new();
    let epoch = request.node_request.epoch.content_identity();
    neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
        store,
        host,
        neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
            node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: request.node_request,
                policy: request.node_policy,
            },
            source: request.source,
            artifact: request.artifact,
            current: authority(),
        },
        placement,
        &mut writer,
    )
    .map_err(|_| "admitted private copies")?;
    let records = &host.source_records;
    let parents: Vec<_> = records.iter().map(|r| r.content_identity).collect();
    store
        .persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: request.artifact,
                epoch,
                source_parents: &parents,
                bytes: b"cached projection",
            },
            placement,
            authority(),
            &mut writer,
        )
        .map_err(|_| "cache copy")?;
    let source = records[0].content_identity;
    let inventory = store
        .inventory_for_source(source, placement, &mut audit(host, source, authority())?)
        .map_err(|_| "captured source inventory")?;
    assert!(inventory.is_local_enumeration_complete);
    assert!(inventory.copies.iter().any(|copy| {
        copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache
            && copy.content == digest(b"cached projection")
            && copy.source_parents == parents
    }));
    Ok(())
}

fn verify_reopened_page(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &mut super::super::super::super::ingestion_support::TestHost,
    reviewed: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    request: neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'_>,
) -> TestResult<()> {
    let before = host.source_reads;
    host.source_bytes[0].clear();
    let mut current = Fresh {
        current: authority(),
        calls: 0,
    };
    let page = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRead::new(
            store,
            host,
            &mut current,
            reviewed,
        ),
        request,
    )
    .map_err(|_| "later query zoom")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { spans, .. } = page
    else {
        return Err("later authorized page");
    };
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].bytes, b"alpha");
    assert_eq!(host.source_reads, before);
    Ok(())
}

// Storage control: a later authorized read retains the original candidate commit epoch.
#[test]
fn later_authorized_query_captures_under_original_candidate_commit_epoch() -> TestResult<()> {
    let (mut host, mut node, mut source, query_policy, artifact) =
        super::super::published_with(Some("source-a"))?;
    super::super::invalidation::newer_epoch(&mut host, &mut node, &mut source)?;
    let original_commit = host.canonical[0].0;
    assert_ne!(original_commit, node.epoch);
    let reviewed = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = super::FreshWrite::new();
    neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
        &mut store,
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
            node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: node.clone(),
                policy: query_policy,
            },
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy: query_policy,
            },
            artifact: &artifact,
            current: authority(),
        },
        &reviewed,
        &mut writer,
    )
    .map_err(|_| "later query preserves original commit")?;
    let content = host.canonical[0].1.content_identity();
    let actual = store
        .read_exact(
            neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
                artifact: &artifact,
                epoch: original_commit.content_identity(),
                content,
            },
            &reviewed,
            &mut reader(authority()),
        )
        .map_err(|_| "original commit readback")?;
    assert_eq!(actual, host.canonical[0].1.content());
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
                    artifact: &artifact,
                    epoch: node.epoch.content_identity(),
                    content,
                },
                &reviewed,
                &mut reader(authority())
            )
            .is_err()
    );
    drop(store);
    let store = reopen(&root.0)?;
    verify_reopened_page(
        &store,
        &mut host,
        &reviewed,
        super::super::request(node, source, query_policy, &artifact, None),
    )
}

fn verify_reopened_sources(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::super::super::super::ingestion_support::TestHost,
    source_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
) -> TestResult<()> {
    for record in &host.source_records {
        let inventory = store
            .inventory_for_source(
                record.content_identity,
                placement,
                &mut audit(host, record.content_identity, authority())?,
            )
            .map_err(|_| "source inventory")?;
        assert_eq!(inventory.copies.len(), 6);
        assert_eq!(inventory.locations.len(), 6);
        assert!(inventory.is_local_enumeration_complete);
        assert!(
            inventory
                .copies
                .iter()
                .all(|copy| copy.review == super::super::super::super::support::id(75))
        );
        assert!(
            inventory.copies.iter().any(|copy| copy.kind
                == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache)
        );
        let bytes = store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                    artifact: &record.artifact_id,
                    epoch: source_epoch,
                    content: record.content_identity,
                },
                placement,
                &mut reader(authority()),
            )
            .map_err(|_| "reopened source bytes")?;
        assert_eq!(digest(&bytes), record.content_identity);
    }
    Ok(())
}

fn verify_cache_retry(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    copy: neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy<'_>,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    writer: &mut FreshWrite,
) -> TestResult<()> {
    let expected = digest(copy.bytes);
    let retry = neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
        artifact: copy.artifact,
        epoch: copy.epoch,
        source_parents: copy.source_parents,
        bytes: copy.bytes,
    };
    let cache = store
        .persist_cache(copy, placement, authority(), writer)
        .map_err(|_| "cache copy")?;
    let readback = store
        .read_exact(
            neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache,
                artifact: retry.artifact,
                epoch: retry.epoch,
                content: expected,
            },
            placement,
            &mut reader(authority()),
        )
        .map_err(|_| "cache byte readback")?;
    assert_eq!(readback.as_slice(), retry.bytes);
    let repaired = store
        .persist_cache(retry, placement, authority(), writer)
        .map_err(|_| "cache durable retry")?;
    assert_eq!(repaired, cache);
    Ok(())
}

// Storage control: the candidate and each copied source survive process reopen.
#[test]
fn published_candidate_and_each_source_survive_process_reopen() -> TestResult<()> {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = FreshWrite::new();
    let (copied, retried) = {
        let mut publish = || {
            neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
                &mut store,
                &mut host,
                neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
                    node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                        request: node.clone(),
                        policy: query_policy,
                    },
                    source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                        request: source.clone(),
                        policy: query_policy,
                    },
                    artifact: &artifact,
                    current: authority(),
                },
                &placement,
                &mut writer,
            )
        };
        let copied = publish().map_err(|_| "authorized published copy")?;
        assert_eq!(copied.sources.len(), 2);
        assert_ne!(copied.candidate, copied.manifest);
        let retried = publish().map_err(|_| "durably repaired idempotent copy")?;
        (copied, retried)
    };
    assert_eq!(retried.candidate, copied.candidate);
    assert_eq!(retried.manifest, copied.manifest);
    assert_eq!(retried.sources, copied.sources);
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    verify_cache_retry(
        &mut store,
        neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
            artifact: &artifact,
            epoch: node.epoch.content_identity(),
            source_parents: &parents,
            bytes: b"cached projection",
        },
        &placement,
        &mut writer,
    )?;
    drop(store);
    let reopened = reopen(&root.0)?;
    verify_reopened_sources(
        &reopened,
        &host,
        source.epoch.content_identity(),
        &placement,
    )?;
    super::verify_child_reopen(&root.0)?;
    Ok(())
}
