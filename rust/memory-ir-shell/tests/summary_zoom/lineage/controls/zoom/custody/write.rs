use super::*;

// Storage control: each physical copy needs fresh write authority.
#[test]
fn mid_capture_revocation_or_expiry_keeps_only_prior_copies_without_receipt() -> TestResult<()> {
    for (stop_at, expires) in [(2, false), (3, false), (2, true)] {
        let (mut host, node, source, query_policy, artifact) = super::super::published()?;
        let placement = placement(&host)?;
        let root = root()?;
        let mut store = reopen(&root.0)?;
        let mut writer = FreshWrite::new();
        writer.revoke_on = (!expires).then_some(stop_at);
        writer.expire_on = expires.then_some(stop_at);
        let result =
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
                &mut writer,
            );
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)
        ));
        assert_eq!(writer.calls, stop_at);
        let mut audit = authority();
        audit.can_store = false;
        audit.decision_identity = super::super::super::super::support::id(89);
        let inventory = store
            .inventory_for_source(
                host.source_records[0].content_identity,
                &placement,
                &mut super::audit(&host, host.source_records[0].content_identity, audit)?,
            )
            .map_err(|_| "partial custody audit")?;
        assert_eq!(inventory.copies.len(), stop_at.saturating_sub(1));
        assert!(!inventory.is_local_enumeration_complete);
        assert_eq!(
            std::fs::read_dir(&root.0)
                .map_err(|_| "partial directory")?
                .count(),
            stop_at.saturating_sub(1)
        );
    }
    Ok(())
}

#[test]
fn cache_publication_cannot_reuse_an_initial_grant_after_revocation() -> TestResult<()> {
    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = FreshWrite::new();
    writer.revoke_on = Some(1);
    let result = store.persist_cache(
        neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
            artifact: &artifact,
            epoch: node.epoch.content_identity(),
            source_parents: &parents,
            bytes: b"cached projection",
        },
        &placement,
        authority(),
        &mut writer,
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)
    ));
    assert_eq!(writer.calls, 1);
    assert_eq!(
        std::fs::read_dir(&root.0)
            .map_err(|_| "denied cache directory")?
            .count(),
        0
    );
    Ok(())
}

// Storage control: the absent (all-zero) epoch is refused before any file is
// written, so a retry is refused the same way instead of meeting a leftover
// file; the same copy at its commit epoch is published.
#[test]
fn cache_publication_refuses_a_zero_epoch_before_writing() -> TestResult<()> {
    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut writer = FreshWrite::new();
    for _attempt in 0..2 {
        let result = store.persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: &artifact,
                epoch: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                    [0; 32],
                ),
                source_parents: &parents,
                bytes: b"cached projection",
            },
            &placement,
            authority(),
            &mut writer,
        );
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)
        ));
        assert_eq!(
            std::fs::read_dir(&root.0)
                .map_err(|_| "refused cache directory")?
                .count(),
            0
        );
    }
    store
        .persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: &artifact,
                epoch: node.epoch.content_identity(),
                source_parents: &parents,
                bytes: b"cached projection",
            },
            &placement,
            authority(),
            &mut writer,
        )
        .map_err(|_| "cache publication at the commit epoch")?;
    assert_eq!(
        std::fs::read_dir(&root.0)
            .map_err(|_| "published cache directory")?
            .count(),
        1
    );
    Ok(())
}

// Storage control: one source-parent set gives byte-identical cache files
// and inventory records in canonical order, whatever order the caller uses.
#[test]
fn cache_publication_is_independent_of_source_parent_order() -> TestResult<()> {
    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    assert_eq!(parents.len(), 2);
    let reversed = parents.iter().rev().copied().collect::<Vec<_>>();
    let mut published = Vec::new();
    for order in [&parents, &reversed] {
        let root = root()?;
        let mut store = reopen(&root.0)?;
        store
            .persist_cache(
                neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                    artifact: &artifact,
                    epoch: node.epoch.content_identity(),
                    source_parents: order,
                    bytes: b"cached projection",
                },
                &placement,
                authority(),
                &mut FreshWrite::new(),
            )
            .map_err(|_| "cache publication")?;
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&root.0).map_err(|_| "cache directory")? {
            let entry = entry.map_err(|_| "cache entry")?;
            files.push((
                entry.file_name(),
                std::fs::read(entry.path()).map_err(|_| "cache file")?,
            ));
        }
        let inventory = store
            .inventory_for_source(
                parents[0],
                &placement,
                &mut audit(&host, parents[0], authority())?,
            )
            .map_err(|_| "cache inventory")?;
        published.push((files, inventory.copies));
    }
    assert_eq!(published[0], published[1]);
    let mut canonical = parents;
    canonical.sort();
    let copies = &published[0].1;
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].source_parents, canonical);
    Ok(())
}

// Storage control: direct byte reads recheck current authority, not caller snapshots.
#[test]
fn direct_byte_read_rechecks_a_current_port_not_the_caller_snapshot() -> TestResult<()> {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let mut store = reopen(&root.0)?;
    neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
        &mut store,
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
            node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: node.clone(),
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
    let identity = host.canonical[0].1.content_identity();
    let target = || neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
        kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
        artifact: &artifact,
        epoch: node.epoch.content_identity(),
        content: identity,
    };
    let mut current = reader(authority());
    let bytes = store
        .read_exact(target(), &placement, &mut current)
        .map_err(|_| "first direct read")?;
    assert_eq!(digest(&bytes), identity);
    current.current.can_store = false;
    assert!(
        store
            .read_exact(target(), &placement, &mut current)
            .is_err()
    );
    current.current = authority();
    current.current.current_time = current.current.valid_until;
    assert!(
        store
            .read_exact(target(), &placement, &mut current)
            .is_err()
    );
    assert_eq!(current.calls, 3);
    Ok(())
}

fn verify_direct_readback(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::super::super::super::ingestion_support::TestHost,
    node: &neural_stream_memory_ir_query_core::query::Request,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
) -> TestResult<()> {
    let mut direct = reader(authority());
    assert_eq!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
                    artifact,
                    epoch: node.epoch.content_identity(),
                    content: host.canonical[0].1.content_identity(),
                },
                placement,
                &mut direct
            )
            .map_err(|_| "candidate read")?,
        host.canonical[0].1.content()
    );
    assert_eq!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Manifest,
                    artifact,
                    epoch: node.epoch.content_identity(),
                    content: host.canonical[0].1.manifest_identity(),
                },
                placement,
                &mut direct
            )
            .map_err(|_| "manifest read")?,
        host.canonical[0].1.manifest()
    );
    assert_eq!(direct.calls, 2);
    Ok(())
}

/// Run only when the process-reopen parent sends its private root on stdin.
#[test]
#[ignore = "exercised by the process-reopen parent with an explicit root"]
fn child_readback() -> TestResult<()> {
    let mut root = String::new();
    std::io::stdin()
        .read_line(&mut root)
        .map_err(|_| "private root input")?;
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let store = reopen(std::path::Path::new(root.trim_end_matches('\n')))?;
    assert_ne!(node.epoch, source.epoch);
    verify_direct_readback(&store, &host, &node, &artifact, &placement)?;
    let before = host.source_reads;
    for bytes in &mut host.source_bytes {
        bytes.clear();
    }
    let mut fresh = Fresh {
        current: authority(),
        calls: 0,
    };
    let candidate = neural_stream_memory_ir_shell::summary_zoom::lineage::inspect(
        &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRead::new(
            &store, &mut host, &mut fresh, &placement,
        ),
        node.clone(),
        query_policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy: query_policy,
        },
        &artifact,
    )
    .map_err(|_| "reopened full authorized lineage read")?;
    assert_eq!(candidate.epoch, source.epoch);
    assert_eq!(candidate.leaves.len(), 2);
    assert!(fresh.calls >= 3);
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRead::new(
            &store, &mut host, &mut fresh, &placement,
        ),
        super::super::request(node, source, query_policy, &artifact, None),
    )
    .map_err(|_| "reopened authorized zoom")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { spans, .. } = response
    else {
        return Err("reopened zoom page");
    };
    assert_eq!(spans[0].bytes, b"alpha");
    assert_eq!(host.source_reads, before);
    Ok(())
}

#[test]
fn scoped_inventory_omits_verified_unrelated_subject_copy() -> TestResult<()> {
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
    assert_ne!(a, b);
    let baseline = store
        .inventory_for_source(a, &placement, &mut audit(&host, a, authority())?)
        .map_err(|_| "initial A-only inventory")?;
    assert!(baseline.is_local_enumeration_complete);
    let (sources, derived) = items(&host)?;
    let b_placement = neural_stream_memory_ir_shell::summary_zoom::custody::Placement::new(
        vec![sources[1]],
        vec![*derived.last().ok_or("cache grant")?],
        authority(),
    )
    .map_err(|_| "independent B review")?;
    store
        .persist_cache(
            neural_stream_memory_ir_shell::summary_zoom::custody::CacheCopy {
                artifact: &host.source_records[1].artifact_id,
                epoch: node.epoch.content_identity(),
                source_parents: &[b],
                bytes: b"cached projection",
            },
            &b_placement,
            authority(),
            &mut FreshWrite::new(),
        )
        .map_err(|_| "independent B cache")?;
    let observed = store
        .inventory_for_source(a, &placement, &mut audit(&host, a, authority())?)
        .map_err(|_| "A scoped inventory after B publication")?;
    assert_eq!(observed.copies, baseline.copies);
    assert_eq!(observed.locations, baseline.locations);
    assert!(observed.unknown_locations.is_empty());
    assert!(observed.is_local_enumeration_complete);
    Ok(())
}

fn indexed_identity(index: usize) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut digest = [0; 32];
    digest[..8].copy_from_slice(
        &u64::try_from(index)
            .expect("small fixture index")
            .to_be_bytes(),
    );
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(digest)
}

fn indexed_items(
    start: usize,
    count: usize,
    is_source: bool,
) -> Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item> {
    (start..start + count)
        .map(|index| item(indexed_identity(index), is_source))
        .collect()
}

// Storage control: source, derived, and total-copy limits are inclusive only at their bounds.
#[test]
fn placement_enforces_exact_source_and_copy_count_edges() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{Error, Placement};

    let at_limit = Placement::new(
        indexed_items(1, 64, true),
        indexed_items(100, 192, false),
        authority(),
    );
    assert!(at_limit.is_ok());

    let excess_sources = Placement::new(
        indexed_items(1, 65, true),
        indexed_items(1_000, 1, false),
        authority(),
    );
    assert!(matches!(excess_sources, Err(Error::Unavailable)));

    let excess_derived = Placement::new(
        indexed_items(1, 1, true),
        indexed_items(100, 193, false),
        authority(),
    );
    assert!(matches!(excess_derived, Err(Error::Unavailable)));

    let excess_total = Placement::new(
        indexed_items(1, 64, true),
        indexed_items(100, 193, false),
        authority(),
    );
    assert!(matches!(excess_total, Err(Error::Unavailable)));
    Ok(())
}

// Storage control: repeated source or derived content identities are refused.
#[test]
fn placement_rejects_repeated_source_and_derived_identities() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{Error, Placement};

    let source = item(indexed_identity(1), true);
    let derived = item(indexed_identity(2), false);
    assert!(matches!(
        Placement::new(vec![source, source], vec![derived], authority()),
        Err(Error::Unavailable)
    ));

    let source = item(indexed_identity(3), true);
    let derived = item(indexed_identity(4), false);
    assert!(matches!(
        Placement::new(vec![source], vec![derived, derived], authority()),
        Err(Error::Unavailable)
    ));
    Ok(())
}

// Storage control: placement requires the storage core's accepted decision.
#[test]
fn placement_rejects_a_denied_storage_decision() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{Error, Placement};

    let mut denied = authority();
    denied.can_store = false;
    assert!(matches!(
        Placement::new(
            vec![item(indexed_identity(1), true)],
            vec![item(indexed_identity(2), false)],
            denied,
        ),
        Err(Error::Unavailable)
    ));
    Ok(())
}

// Storage control: cache lineage must contain every reviewed source and no foreign parent.
#[test]
fn cache_publication_requires_the_exact_source_parent_set() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{CacheCopy, Error};

    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    assert_eq!(parents.len(), 2);
    let invalid_parent_sets = [vec![parents[0]], vec![parents[0], indexed_identity(10_000)]];

    for source_parents in invalid_parent_sets {
        let root = root()?;
        let mut store = reopen(&root.0)?;
        let mut writer = FreshWrite::new();
        let result = store.persist_cache(
            CacheCopy {
                artifact: &artifact,
                epoch: node.epoch.content_identity(),
                source_parents: &source_parents,
                bytes: b"cached projection",
            },
            &placement,
            authority(),
            &mut writer,
        );
        assert!(matches!(result, Err(Error::Unavailable)));
        assert_eq!(writer.calls, 0);
    }
    Ok(())
}

// Storage control: private inventory is scoped to an independently reviewed source.
#[test]
fn inventory_rejects_a_source_absent_from_reviewed_placement() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::Error;

    let (host, _, _, _, _) = super::super::published()?;
    let placement = placement(&host)?;
    let root = root()?;
    let store = reopen(&root.0)?;
    let unknown = indexed_identity(20_000);
    let mut observed = audit(&host, unknown, authority())?;
    let result = store.inventory_for_source(unknown, &placement, &mut observed);
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(observed.calls, 0);
    Ok(())
}

// Storage control: a current placement must retain its exact decision and policy identities.
#[test]
fn cache_publication_requires_matching_decision_and_policy_identities() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{CacheCopy, Error};

    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();

    for mismatch_policy in [false, true] {
        let mut current = authority();
        if mismatch_policy {
            current.policy_identity = super::super::super::super::support::id(99);
        } else {
            current.decision_identity = super::super::super::super::support::id(99);
        }
        let root = root()?;
        let mut store = reopen(&root.0)?;
        let mut writer = FreshWrite::new();
        writer.current = current;
        let result = store.persist_cache(
            CacheCopy {
                artifact: &artifact,
                epoch: node.epoch.content_identity(),
                source_parents: &parents,
                bytes: b"cached projection",
            },
            &placement,
            current,
            &mut writer,
        );
        assert!(matches!(result, Err(Error::Unavailable)));
        assert_eq!(writer.calls, 0);
    }
    Ok(())
}

// Storage control: a stale initial grant cannot be replaced by a later write observation.
#[test]
fn cache_publication_requires_initial_storage_permission() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{CacheCopy, Error};

    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
    let root = root()?;
    let mut store = reopen(&root.0)?;
    let mut initial = authority();
    initial.can_store = false;
    let mut writer = FreshWrite::new();
    let result = store.persist_cache(
        CacheCopy {
            artifact: &artifact,
            epoch: node.epoch.content_identity(),
            source_parents: &parents,
            bytes: b"cached projection",
        },
        &placement,
        initial,
        &mut writer,
    );
    assert!(matches!(result, Err(Error::Unavailable)));
    assert_eq!(writer.calls, 0);
    Ok(())
}

// Storage control: write observations cannot predate their initial permission snapshot.
#[test]
fn cache_publication_requires_monotone_write_times() -> TestResult<()> {
    use neural_stream_memory_ir_shell::summary_zoom::custody::{CacheCopy, Error};

    let (host, node, _, _, artifact) = super::super::published()?;
    let placement = placement(&host)?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();

    for (observed_at, current_time, allowed) in [
        (99, 110, false),
        (101, 108, false),
        (100, 110, true),
        (101, 109, true),
    ] {
        let root = root()?;
        let mut store = reopen(&root.0)?;
        let mut writer = FreshWrite::new();
        writer.current.observed_at = observed_at;
        writer.current.current_time = current_time;
        let result = store.persist_cache(
            CacheCopy {
                artifact: &artifact,
                epoch: node.epoch.content_identity(),
                source_parents: &parents,
                bytes: b"cached projection",
            },
            &placement,
            authority(),
            &mut writer,
        );
        if allowed {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(Error::Unavailable)));
            assert_eq!(writer.calls, 1);
        }
    }
    Ok(())
}
