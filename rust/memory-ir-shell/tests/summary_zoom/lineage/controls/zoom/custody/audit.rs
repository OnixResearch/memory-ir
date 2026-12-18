use super::*;

fn verify_withdrawn(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &mut super::super::super::super::ingestion_support::TestHost,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    request: neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'_>,
) -> TestResult<neural_stream_memory_ir_core::summary_zoom::storage::Authority> {
    let source_id = host.source_records[0].content_identity;
    let withdrawn_artifact = host.source_records[0].artifact_id.clone();
    super::super::retention::observe_current(
        host,
        &request.source.request,
        &withdrawn_artifact,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn,
    )?;
    let mut revoked = authority();
    revoked.can_store = false;
    revoked.can_audit = true;
    revoked.decision_identity = super::super::super::super::support::id(89);
    let after_withdrawal = store
        .inventory_for_source(source_id, placement, &mut audit(host, source_id, revoked)?)
        .map_err(|_| "authorized post-withdrawal audit")?;
    assert_eq!(after_withdrawal.copies.len(), 5);
    assert!(!after_withdrawal.is_local_enumeration_complete);
    let mut denied_reader = reader(revoked);
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
                    artifact: request.artifact,
                    epoch: request.node_request.epoch.content_identity(),
                    content: host.canonical[0].1.content_identity(),
                },
                placement,
                &mut denied_reader
            )
            .is_err()
    );
    assert_eq!(denied_reader.calls, 1);
    let mut fresh = reader(revoked);
    let page = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRead::new(
            store, host, &mut fresh, placement,
        ),
        request,
    )
    .map_err(|_| "withdrawn zoom audit")?;
    assert_eq!(
        page,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(revoked)
}

fn verify_unknown_stage(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::super::super::super::ingestion_support::TestHost,
    root: &std::path::Path,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    revoked: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
) -> TestResult<()> {
    std::fs::write(
        root.join(".unresolved.stage"),
        b"pending sensitive derivative",
    )
    .map_err(|_| "stage write")?;
    let source_id = host.source_records[0].content_identity;
    let inventory = store
        .inventory_for_source(source_id, placement, &mut audit(host, source_id, revoked)?)
        .map_err(|_| "incomplete inventory")?;
    assert!(!inventory.is_local_enumeration_complete);
    assert_eq!(inventory.unknown_locations.len(), 1);
    assert!(inventory.locations.iter().any(|row| !row.observed));
    Ok(())
}

fn verify_corrupted_manifest(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    root: &std::path::Path,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    target: neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget<'_>,
) -> TestResult<()> {
    let manifest_hex = blake3::Hash::from_bytes(target.content.digest_bytes()).to_hex();
    let manifest_file = std::fs::read_dir(root)
        .map_err(|_| "vault listing")?
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(manifest_hex.as_str())
        })
        .ok_or("manifest file")?;
    assert!(
        manifest_file
            .file_type()
            .map_err(|_| "manifest type")?
            .is_file()
    );
    let mut bytes = std::fs::read(manifest_file.path()).map_err(|_| "manifest file read")?;
    let last = bytes.last_mut().ok_or("manifest bytes")?;
    *last ^= 1;
    std::fs::write(manifest_file.path(), bytes).map_err(|_| "manifest corruption")?;
    assert!(
        store
            .read_exact(target, placement, &mut reader(authority()))
            .is_err()
    );
    Ok(())
}

#[test]
fn denial_tamper_and_unknown_stage_never_claim_complete_inventory() -> TestResult<()> {
    let (mut host, node, source, policy_query, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = FreshWrite::new();
    let source_id = host.source_records[0].content_identity;
    let mut revoked = authority();
    revoked.can_store = false;
    revoked.can_audit = false;
    assert!(
        store
            .inventory_for_source(
                source_id,
                &placement,
                &mut audit(&host, source_id, revoked)?
            )
            .is_err()
    );
    let copied =
        neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
            &mut store,
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
                node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: node.clone(),
                    policy: policy_query,
                },
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source.clone(),
                    policy: policy_query,
                },
                artifact: &artifact,
                current: authority(),
            },
            &placement,
            &mut writer,
        )
        .map_err(|_| "admitted copy")?;
    let revoked = verify_withdrawn(
        &store,
        &mut host,
        &placement,
        super::super::request(node.clone(), source, policy_query, &artifact, None),
    )?;
    verify_unknown_stage(&store, &host, &root.0, &placement, revoked)?;
    verify_corrupted_manifest(
        &store,
        &root.0,
        &placement,
        neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
            kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Manifest,
            artifact: &artifact,
            epoch: node.epoch.content_identity(),
            content: host.canonical[0].1.manifest_identity(),
        },
    )?;
    assert_ne!(copied.candidate, copied.manifest);
    Ok(())
}

fn rejected_observations(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    source_id: neural_stream_memory_ir_contracts_core::ContentIdentity,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    host: &super::super::super::super::ingestion_support::TestHost,
    observed: &mut FreshAudit,
) -> TestResult<()> {
    observed.current.can_audit = false;
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.current = authority();
    observed.current.current_time = observed.current.valid_until;
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.current = authority();
    observed.grants[0].review_identity = super::super::super::super::support::id(87);
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.grants = grants(host, authority())?;
    observed
        .grants
        .last_mut()
        .ok_or("derived audit grant")?
        .review_identity = super::super::super::super::support::id(87);
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.grants = grants(host, authority())?;
    observed.current.policy_identity = super::super::super::super::support::id(87);
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.current = authority();
    observed.source = host.source_records[1].content_identity;
    assert!(
        store
            .inventory_for_source(source_id, placement, observed)
            .is_err()
    );
    observed.source = source_id;
    Ok(())
}

// Storage control: each inventory rechecks scoped source, policy, and time grants.
#[test]
fn rechecks_source_review_policy_and_time_on_every_inventory() -> TestResult<()> {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let source_epoch = source.epoch.content_identity();
    neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
        &mut store,
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
            node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: node,
                policy: query_policy,
            },
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source,
                policy: query_policy,
            },
            artifact: &artifact,
            current: authority(),
        },
        &placement,
        &mut FreshWrite::new(),
    )
    .map_err(|_| "authorized byte copy")?;
    let source_id = host.source_records[0].content_identity;
    let mut observed = audit(&host, source_id, authority())?;
    assert_eq!(
        store
            .inventory_for_source(source_id, &placement, &mut observed)
            .map_err(|_| "first scoped audit")?
            .copies
            .len(),
        5
    );
    rejected_observations(&store, source_id, &placement, &host, &mut observed)?;
    observed.current.can_store = false;
    observed.current.decision_identity = super::super::super::super::support::id(89);
    observed.grants = grants(&host, observed.current)?;
    assert_eq!(
        store
            .inventory_for_source(source_id, &placement, &mut observed)
            .map_err(|_| "authorized audit without payload use")?
            .copies
            .len(),
        5
    );
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                    artifact: &host.source_records[0].artifact_id,
                    epoch: source_epoch,
                    content: source_id,
                },
                &placement,
                &mut reader(observed.current)
            )
            .is_err()
    );
    assert_eq!(observed.calls, 8);
    Ok(())
}
