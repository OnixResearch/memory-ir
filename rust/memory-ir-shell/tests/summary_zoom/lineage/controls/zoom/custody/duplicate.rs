use super::*;

pub(super) type Setup = (
    super::super::super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_contracts_core::ArtifactId,
);

fn admitted_same_bytes() -> TestResult<Setup> {
    let (mut host, _, source, policy, mut candidate) =
        super::super::super::fixture::sample_source(None)?;
    let identity = host.source_records[0].content_identity;
    host.source_bytes[1] = host.source_bytes[0].clone();
    host.source_records[1].content_identity = identity;
    let sibling = &host.source_records[1].artifact_id;
    host.state
        .artifacts
        .iter_mut()
        .find(|entry| &entry.artifact_id == sibling)
        .ok_or("second source state")?
        .content_identity = identity;
    candidate.leaves.clear();
    for (index, (start, end)) in [(0, 2), (2, 5)].into_iter().enumerate() {
        let span = &host.source_bytes[index][start..end];
        candidate
            .leaves
            .push(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: neural_stream_memory_ir_shell::summary_zoom::leaf_identity(
                    identity,
                    neural_stream_memory_ir_shell::summary_zoom::ByteRange {
                        start_bytes: start as u64,
                        end_bytes: end as u64,
                    },
                    span,
                ),
                source: identity,
                start_bytes: start as u64,
                end_bytes: end as u64,
                chronology: 10,
            });
    }
    candidate.children = candidate.leaves.iter().map(|leaf| leaf.child).collect();
    debug_assert_ne!(
        host.source_records[0].artifact_id,
        host.source_records[1].artifact_id
    );
    admit_changed(host, source, policy, candidate)
}

fn bind_candidate(
    candidate: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> TestResult<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload> {
    candidate.manifest = digest(
        &neural_stream_memory_ir_shell::summary_zoom::canonical_manifest(candidate)
            .map_err(|_| "source manifest")?,
    );
    let payload = super::super::super::fixture::payload(candidate)?;
    candidate.content = digest(
        &neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payload,
            candidate.policy,
        )
        .map_err(|_| "source payload")?
        .canonical_preserves,
    );
    Ok(payload)
}

pub(super) fn admit_changed(
    mut host: super::super::super::super::ingestion_support::TestHost,
    mut source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    mut candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> TestResult<Setup> {
    let payload = bind_candidate(&mut candidate)?;
    let mut envelope = super::super::super::super::ingestion_support::envelope()?;
    envelope.role = "derived-summary".to_string();
    envelope.source_role = "model".to_string();
    envelope.artifact_id = "derived-note".to_string();
    envelope.payload = payload;
    envelope.content_digest = candidate.content.digest_bytes();
    envelope.provenance_digests = candidate
        .children
        .iter()
        .map(|child| child.digest_bytes())
        .collect();
    envelope.provenance_digest = candidate.manifest.digest_bytes();
    let command = neural_stream_memory_ir_shell::ingestion::map_inbound(
        envelope,
        super::super::super::super::ingestion_support::admission_context(),
    )
    .map_err(|_| "source admission command")?;
    let artifact = command.artifact_id.clone();
    let repository = super::super::super::super::ingestion_support::write_context(
        command.admission_identity,
        command.content_identity,
    );
    let request = neural_stream_memory_ir_shell::ingestion::AdmissionRequest::new(
        command,
        super::super::super::super::ingestion_support::admission_policy(),
        repository,
        "fixture-inbound".to_string(),
    );
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admit changed source lineage")?;
    let mut node = source.clone();
    node.epoch = super::super::super::super::support::epoch(22);
    node.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    node.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    node.authority.decision_identity = super::super::super::super::support::id(9);
    source.authority.decision_identity = super::super::super::super::support::id(9);
    debug_assert_eq!(
        node.authority.decision_identity,
        source.authority.decision_identity
    );
    debug_assert_ne!(candidate.content, candidate.manifest);
    Ok((host, node, source, policy, artifact))
}

fn verify_distinct_locations(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::super::super::super::ingestion_support::TestHost,
    reviewed: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    source_id: neural_stream_memory_ir_contracts_core::ContentIdentity,
    source_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> TestResult<()> {
    let (mut grant_items, derived) = items(host)?;
    grant_items.dedup_by_key(|item| item.content_identity);
    let grants = grant_items
        .into_iter()
        .chain(derived)
        .map(
            |item| neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant {
                content_identity: item.content_identity,
                review_identity: item.review_identity,
                policy_identity: authority().policy_identity,
                decision_identity: authority().decision_identity,
            },
        )
        .collect::<Vec<_>>();
    let mut auditor = super::FreshAudit {
        source: source_id,
        grants,
        current: authority(),
        calls: 0,
    };
    let inventory = store
        .inventory_for_source(source_id, reviewed, &mut auditor)
        .map_err(|_| "duplicate source inventory")?;
    assert_eq!(auditor.calls, 1);
    assert!(inventory.is_local_enumeration_complete);
    assert_eq!(
        inventory
            .copies
            .iter()
            .filter(|copy| copy.kind
                == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source)
            .count(),
        2
    );
    assert_eq!(inventory.locations.len(), 7);
    for record in &host.source_records {
        assert_eq!(
            store
                .read_exact(
                    neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                        kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                        artifact: &record.artifact_id,
                        epoch: source_epoch,
                        content: source_id,
                    },
                    reviewed,
                    &mut reader(authority())
                )
                .map_err(|_| "duplicate source readback")?,
            b"alpha"
        );
    }
    Ok(())
}

#[test]
fn distinct_source_artifacts_sharing_bytes_keep_both_physical_locations() -> TestResult<()> {
    let (mut host, node, source, policy, artifact) = admitted_same_bytes()?;
    assert_eq!(host.source_records.len(), 2);
    assert_eq!(
        host.source_records[0].content_identity,
        host.source_records[1].content_identity
    );
    let (mut sources, derived) = items(&host)?;
    sources.dedup_by_key(|item| item.content_identity);
    let reviewed = neural_stream_memory_ir_shell::summary_zoom::custody::Placement::new(
        sources,
        derived,
        authority(),
    )
    .map_err(|_| "reviewed duplicate-byte group")?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = super::FreshWrite::new();
    let copied =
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
        .map_err(|_| "copy distinct source artifacts")?;
    assert_eq!(copied.sources.len(), 2);
    assert_ne!(copied.sources[0], copied.sources[1]);
    let source_id = host.source_records[0].content_identity;
    store
        .persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: &artifact,
                epoch: node.epoch.content_identity(),
                source_parents: &[source_id],
                bytes: b"cached projection",
            },
            &reviewed,
            authority(),
            &mut writer,
        )
        .map_err(|_| "source-linked cache")?;
    verify_distinct_locations(
        &store,
        &host,
        &reviewed,
        source_id,
        source.epoch.content_identity(),
    )
}

#[test]
fn scoped_inventory_fails_on_a_dependent_copy_without_a_review() -> TestResult<()> {
    let (mut host, node, source, policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    super::historical::capture_with_cache(
        &mut store,
        &mut host,
        &placement,
        super::super::request(node.clone(), source, policy, &artifact, None),
    )?;
    let a = host.source_records[0].content_identity;
    let b = host.source_records[1].content_identity;
    let foreign = b"separately reviewed derivative of A";
    let b_placement = neural_stream_memory_ir_shell::summary_zoom::custody::Placement::new(
        items(&host)?.0,
        vec![item(digest(foreign), false)],
        authority(),
    )
    .map_err(|_| "different derivative review")?;
    store
        .persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: &host.source_records[1].artifact_id,
                epoch: node.epoch.content_identity(),
                source_parents: &[a, b],
                bytes: foreign,
            },
            &b_placement,
            authority(),
            &mut FreshWrite::new(),
        )
        .map_err(|_| "unreviewed-for-A derivative")?;
    let mut auditor = audit(&host, a, authority())?;
    let observed = store.inventory_for_source(a, &placement, &mut auditor);
    assert!(observed.is_err());
    assert_eq!(auditor.calls, 1);
    Ok(())
}
