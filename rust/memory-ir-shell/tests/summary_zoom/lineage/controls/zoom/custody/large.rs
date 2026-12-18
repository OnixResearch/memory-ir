use super::*;

const PREVIEW_BYTES: usize = 5;

fn admitted_source(size_bytes: usize) -> TestResult<super::duplicate::Setup> {
    let (mut host, _, source, policy, mut candidate) =
        super::super::super::fixture::sample_source(Some("source-a"))?;
    debug_assert!(size_bytes >= PREVIEW_BYTES);
    debug_assert_eq!(candidate.leaves.len(), 1);
    host.source_bytes[0] = vec![b'a'; size_bytes];
    let content = digest(&host.source_bytes[0]);
    let artifact_id = host.source_records[0].artifact_id.clone();
    host.source_records[0].content_identity = content;
    host.state
        .artifacts
        .iter_mut()
        .find(|entry| entry.artifact_id == artifact_id)
        .ok_or("large source state")?
        .content_identity = content;
    let leaf = &mut candidate.leaves[0];
    leaf.source = content;
    leaf.child = neural_stream_memory_ir_shell::summary_zoom::leaf_identity(
        content,
        neural_stream_memory_ir_shell::summary_zoom::ByteRange {
            start_bytes: leaf.start_bytes,
            end_bytes: leaf.end_bytes,
        },
        &host.source_bytes[0][..PREVIEW_BYTES],
    );
    candidate.children[0] = leaf.child;
    super::duplicate::admit_changed(host, source, policy, candidate)
}

struct PurgeExpectation<'a> {
    original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
    expected_copies: usize,
    audit:
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit<'a, super::FreshAudit>,
}

fn verify_observed_purge(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    primary: &mut super::super::retention::observed::LocationStore,
    completeness: &mut super::removal::Completeness,
    expectation: PurgeExpectation<'_>,
    prepared: neural_stream_memory_ir_core::retention::Request,
) -> TestResult<()> {
    let clock = std::rc::Rc::new(std::cell::Cell::new(120));
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut authority = super::removal::Authority {
        now: clock,
        calls: calls.clone(),
    };
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        store,
        primary,
        &mut authority,
        expectation.original,
        expectation.audit,
    )
    .map_err(|_| "accepted private purge binding")?;
    let outcome = handler
        .execute(
            neural_stream_memory_ir_shell::retention::Request {
                idempotency_identity: super::super::super::super::support::id(193),
                request_identity: super::super::super::super::support::id(194),
                facts: prepared,
                adapter_identity: "governed-vault-retention".to_string(),
            },
            completeness,
        )
        .map_err(|_| "complete accepted purge")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("new complete retention receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::PayloadPurged
    );
    assert!(receipt.deletion_complete);
    assert!(receipt.payload_deleted);
    assert!(receipt.unobserved.is_empty());
    assert_eq!(completeness.calls, 1);
    assert_eq!(
        usize::try_from(calls.get()).map_err(|_| "write call count")?,
        expectation.expected_copies
    );
    drop(handler);
    assert!(
        !primary
            .observed_copies()
            .iter()
            .any(|copy| copy.class
                == neural_stream_memory_ir_core::retention::LocationClass::Primary)
    );
    Ok(())
}

fn verify_source_purged(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::super::super::super::ingestion_support::TestHost,
    root: &std::path::Path,
    reviewed: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    source_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> TestResult<()> {
    let sibling = &host.source_records[1];
    let sibling_bytes = store
        .read_exact(
            neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                artifact: &sibling.artifact_id,
                epoch: source_epoch,
                content: sibling.content_identity,
            },
            reviewed,
            &mut super::reader(super::authority()),
        )
        .map_err(|_| "unrelated sibling remains")?;
    assert_eq!(super::digest(&sibling_bytes), sibling.content_identity);
    assert_eq!(
        std::fs::read_dir(root)
            .map_err(|_| "private purge directory")?
            .count(),
        1
    );
    let target = &host.source_records[0];
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                    artifact: &target.artifact_id,
                    epoch: source_epoch,
                    content: target.content_identity,
                },
                reviewed,
                &mut super::reader(super::authority())
            )
            .is_err()
    );
    Ok(())
}

// Storage control: eligible sources up to four megabytes survive reopen and projection.
#[test]
fn admitted_sources_up_to_four_megabytes_survive_reopen_and_projection() -> TestResult<()> {
    for size_bytes in [2_097_152, 4_194_304] {
        let (mut host, node, source, policy, artifact) = admitted_source(size_bytes)?;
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
                    policy,
                },
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source.clone(),
                    policy,
                },
                artifact: &artifact,
                current: authority(),
            },
            &reviewed,
            &mut writer,
        )
        .map_err(|_| "large authorized source capture")?;
        drop(store);
        let store = reopen(&root.0)?;
        let source_record = &host.source_records[0];
        let saved = store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                    artifact: &source_record.artifact_id,
                    epoch: source.epoch.content_identity(),
                    content: source_record.content_identity,
                },
                &reviewed,
                &mut reader(authority()),
            )
            .map_err(|_| "large full-source readback")?;
        assert_eq!(saved.len(), size_bytes);
        assert_eq!(digest(&saved), source_record.content_identity);
        host.source_bytes[0].clear();
        let mut current = Fresh {
            current: authority(),
            calls: 0,
        };
        let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRead::new(
                &store,
                &mut host,
                &mut current,
                &reviewed,
            ),
            super::super::request(node, source, policy, &artifact, None),
        )
        .map_err(|_| "large source zoom")?;
        let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { spans, .. } =
            response
        else {
            return Err("large authorized page");
        };
        assert_eq!(spans[0].bytes, b"aaaaa");
        assert!(current.calls >= 2);
    }
    Ok(())
}

#[test]
fn source_exceeding_full_read_bound_is_not_admitted() -> TestResult<()> {
    assert!(admitted_source(4_194_305).is_err());
    Ok(())
}

// Storage control: a complete external inventory permits observed purge of private copies.
#[test]
fn complete_external_inventory_allows_observed_purge_of_every_private_copy() -> super::TestResult<()>
{
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let reviewed = super::placement(&host)?;
    let root = super::root()?;
    let source_record = host.source_records[0].clone();
    let mut store = super::reopen(&root.0)?;
    super::historical::capture_with_cache(
        &mut store,
        &mut host,
        &reviewed,
        super::super::request(node.clone(), source.clone(), query_policy, &artifact, None),
    )?;
    let inventory = store
        .inventory_for_source(
            source_record.content_identity,
            &reviewed,
            &mut super::audit(&host, source_record.content_identity, super::authority())?,
        )
        .map_err(|_| "restricted physical inventory")?;
    assert!(inventory.is_local_enumeration_complete);
    assert_eq!(inventory.copies.len(), 6);
    let mut facts = super::super::retention::inventory_facts(&source_record);
    facts.locations.extend(inventory.locations.iter().cloned());
    facts
        .dependents
        .push(neural_stream_memory_ir_core::retention::Dependent {
            artifact_id: artifact.clone(),
            kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
            state: neural_stream_memory_ir_core::retention::DependentState::Invalidated,
        });
    let mut prepared =
        super::super::retention::prepare(&mut host, &node, query_policy, &artifact, facts)?;
    super::name_vault_copies(&mut prepared, &inventory);
    let mut primary = super::super::retention::observed::LocationStore::new(&prepared);
    let external_primary = primary
        .observed_copies()
        .into_iter()
        .filter(|row| row.class == neural_stream_memory_ir_core::retention::LocationClass::Primary)
        .collect();
    let mut completeness = super::removal::Completeness {
        external_primary,
        calls: 0,
    };
    let mut auditor = super::audit(&host, source_record.content_identity, super::authority())?;
    verify_observed_purge(
        &mut store,
        &mut primary,
        &mut completeness,
        PurgeExpectation {
            original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
                artifact: source_record.artifact_id.clone(),
                epoch: source.epoch.content_identity(),
                content: source_record.content_identity,
            },
            expected_copies: inventory.copies.len(),
            audit: neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
                placement: &reviewed,
                authority: &mut auditor,
            },
        },
        prepared,
    )?;
    verify_source_purged(
        &store,
        &host,
        &root.0,
        &reviewed,
        source.epoch.content_identity(),
    )
}
