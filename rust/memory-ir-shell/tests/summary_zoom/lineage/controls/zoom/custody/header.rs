use super::*;
use std::os::unix::fs::PermissionsExt;

enum Corruption {
    Parent,
    Review,
    HardLink,
    Collision,
}

#[test]
fn private_root_rejects_insecure_mode_and_symlink() -> TestResult<()> {
    let root = root()?;
    std::fs::set_permissions(&root.0, std::fs::Permissions::from_mode(0o755))
        .map_err(|_| "insecure root mode")?;
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore::open(
            &checkout.join("denied-in-git"),
            checkout,
        )
        .is_err()
    );
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore::open(
            &root.0, checkout
        )
        .is_err()
    );
    std::fs::set_permissions(&root.0, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| "private root mode")?;
    let target = root.0.join("target");
    std::fs::create_dir(&target).map_err(|_| "symlink target")?;
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| "private target mode")?;
    let link = root.0.join("vault-link");
    std::os::unix::fs::symlink(&target, &link).map_err(|_| "root symlink")?;
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore::open(&link, checkout)
            .is_err()
    );
    Ok(())
}

fn overwrite_copy_metadata(path: &std::path::Path, which: &Corruption) -> TestResult<()> {
    let bytes = std::fs::read(path).map_err(|_| "copy read")?;
    let header_len = usize::try_from(u32::from_le_bytes(
        bytes[..4].try_into().map_err(|_| "copy header length")?,
    ))
    .map_err(|_| "header bound")?;
    let content_offset_bytes = 4usize.checked_add(header_len).ok_or("header bound")?;
    let mut wire: serde_json::Value = serde_json::from_slice(
        bytes
            .get(4..content_offset_bytes)
            .ok_or("copy header bound")?,
    )
    .map_err(|_| "copy header decode")?;
    let slot = match which {
        Corruption::Parent => &mut wire["source_parents"][0][0],
        Corruption::Review => &mut wire["review"][0],
        Corruption::HardLink | Corruption::Collision => return Err("not a header mutation"),
    };
    let original = slot.as_u64().ok_or("original bound identity")?;
    *slot = serde_json::json!(if original == 0 {
        1
    } else {
        original.saturating_sub(1)
    });
    let changed = serde_json::to_vec(&wire).map_err(|_| "modified header encode")?;
    let capacity_bytes = bytes
        .len()
        .checked_add(changed.len())
        .ok_or("copy capacity")?;
    let mut file = Vec::with_capacity(capacity_bytes);
    file.extend_from_slice(
        &u32::try_from(changed.len())
            .map_err(|_| "header length")?
            .to_le_bytes(),
    );
    file.extend_from_slice(&changed);
    file.extend_from_slice(
        bytes
            .get(content_offset_bytes..)
            .ok_or("copy content bound")?,
    );
    debug_assert!(content_offset_bytes <= bytes.len());
    debug_assert!(capacity_bytes >= bytes.len());
    std::fs::write(path, file).map_err(|_| "changed header file")
}

struct CorruptionCase {
    host: super::super::super::super::ingestion_support::TestHost,
    node: neural_stream_memory_ir_query_core::query::Request,
    source: neural_stream_memory_ir_query_core::query::Request,
    query_policy: neural_stream_memory_ir_query_core::query::Policy,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    placement: neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    root: Root,
    store: neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    writer: FreshWrite,
    auditor: FreshAudit,
}

fn captured_with_cache() -> TestResult<CorruptionCase> {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = placement(&host)?;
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
        &placement,
        &mut writer,
    )
    .map_err(|_| "published copy")?;
    let parents = host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect::<Vec<_>>();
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
        .map_err(|_| "linked cache")?;
    let source_id = host.source_records[0].content_identity;
    let mut auditor = audit(&host, source_id, authority())?;
    let inventory = store
        .inventory_for_source(source_id, &placement, &mut auditor)
        .map_err(|_| "complete initial inventory")?;
    assert!(inventory.is_local_enumeration_complete);
    assert_eq!(inventory.copies.len(), 6);
    Ok(CorruptionCase {
        host,
        node,
        source,
        query_policy,
        artifact,
        placement,
        root,
        store,
        writer,
        auditor,
    })
}

fn damage_copy(
    root: &std::path::Path,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    which: &Corruption,
) -> TestResult<()> {
    let candidate_hex = blake3::Hash::from_bytes(content.digest_bytes()).to_hex();
    let candidate_file = std::fs::read_dir(root)
        .map_err(|_| "copy listing")?
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(candidate_hex.as_str())
        })
        .ok_or("candidate file")?;
    let path = candidate_file.path();
    debug_assert!(path.starts_with(root));
    debug_assert!(path.is_file());
    if matches!(which, Corruption::HardLink) {
        std::fs::hard_link(&path, root.join("untracked-hardlink")).map_err(|_| "hard link")?;
    } else if matches!(which, Corruption::Collision) {
        std::fs::remove_file(&path).map_err(|_| "remove test copy")?;
        std::fs::create_dir(&path).map_err(|_| "colliding directory")?;
    } else {
        overwrite_copy_metadata(&path, which)?;
    }
    Ok(())
}

fn modified_copy(which: Corruption) -> TestResult<()> {
    let CorruptionCase {
        mut host,
        node,
        source,
        query_policy,
        artifact,
        placement,
        root,
        mut store,
        mut writer,
        mut auditor,
    } = captured_with_cache()?;
    let source_id = host.source_records[0].content_identity;
    damage_copy(&root.0, host.canonical[0].1.content_identity(), &which)?;
    let observed = store
        .inventory_for_source(source_id, &placement, &mut auditor)
        .map_err(|_| "bound inventory")?;
    assert_eq!(auditor.calls, 2);
    assert!(!observed.is_local_enumeration_complete);
    assert!(!observed.unknown_locations.is_empty());
    assert!(observed.locations.iter().any(|location| !location.observed));
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Candidate,
                    artifact: &artifact,
                    epoch: node.epoch.content_identity(),
                    content: host.canonical[0].1.content_identity(),
                },
                &placement,
                &mut reader(authority())
            )
            .is_err()
    );
    if matches!(which, Corruption::Collision) {
        let retry =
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
            retry,
            Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Uncertain)
        ));
    }
    Ok(())
}

#[test]
fn changed_derivative_parent_metadata_cannot_hide_a_copy() -> TestResult<()> {
    modified_copy(Corruption::Parent)
}

#[test]
fn changed_review_identity_never_serves_as_currently_reviewed() -> TestResult<()> {
    modified_copy(Corruption::Review)
}

#[test]
fn linked_external_copy_prevents_private_inventory_completeness() -> TestResult<()> {
    modified_copy(Corruption::HardLink)
}

#[test]
fn failed_publication_collision_never_returns_a_receipt() -> TestResult<()> {
    modified_copy(Corruption::Collision)
}
