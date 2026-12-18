use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

pub(super) fn id(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub(super) fn facts(
    bytes: &[u8],
    rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights,
    status: neural_stream_memory_ir_core::summary_zoom::storage::Status,
) -> neural_stream_memory_ir_core::summary_zoom::storage::Item {
    neural_stream_memory_ir_core::summary_zoom::storage::Item {
        content_identity: id(bytes),
        review_identity: super::super::super::support::id(200),
        rights,
        status,
        sensitivity: neural_stream_memory_ir_core::summary_zoom::storage::Sensitivity::Public,
        is_purge_eligible: false,
        is_use_reviewed: true,
        recorded: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
    }
}

pub(super) fn authority() -> neural_stream_memory_ir_core::summary_zoom::storage::Authority {
    neural_stream_memory_ir_core::summary_zoom::storage::Authority {
        decision_identity: super::super::super::support::id(201),
        policy_identity: super::super::super::support::id(202),
        observed_at: 100,
        valid_until: 200,
        current_time: 110,
        is_current: true,
        can_store: true,
        can_export: true,
        can_audit: true,
    }
}

pub(super) fn with_generated_summary(
    action: impl FnOnce(
        &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
    ) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let pair = super::super::generation::published_pair()?;
    let write = &pair.host.canonical[0].1;
    assert_eq!(pair.first.content, id(write.content()));
    assert_eq!(pair.first.manifest, id(write.manifest()));
    let sources: Vec<_> = pair
        .first
        .leaves
        .iter()
        .map(|leaf| {
            let index = pair
                .host
                .source_records
                .iter()
                .position(|record| record.content_identity == leaf.source)
                .ok_or("source not found")?;
            let bytes = pair.host.source_bytes[index].as_slice();
            let entry = neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
                facts: facts(
                    bytes,
                    neural_stream_memory_ir_core::summary_zoom::storage::Rights::Synthetic,
                    neural_stream_memory_ir_core::summary_zoom::storage::Status::SourceCurrent,
                ),
                bytes,
            };
            Ok(entry)
        })
        .collect::<Result<_, &'static str>>()?;
    action(
        &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture {
            sources: &sources,
            summary: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
                facts: facts(
                    write.content(),
                    neural_stream_memory_ir_core::summary_zoom::storage::Rights::Synthetic,
                    neural_stream_memory_ir_core::summary_zoom::storage::Status::DerivedCurrent,
                ),
                bytes: write.content(),
            },
            manifest: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
                facts: facts(
                    write.manifest(),
                    neural_stream_memory_ir_core::summary_zoom::storage::Rights::Synthetic,
                    neural_stream_memory_ir_core::summary_zoom::storage::Status::DerivedCurrent,
                ),
                bytes: write.manifest(),
            },
            caches: &[],
        },
    )
}

pub(super) fn root() -> Result<(std::path::PathBuf, std::fs::File), &'static str> {
    static NEXT_ROOT_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut created = None;
    for _ in 0..64 {
        let root_count = NEXT_ROOT_COUNT
            .fetch_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |value| value.checked_add(1),
            )
            .map_err(|_| "exhausted fixture directory names")?;
        let candidate = std::path::Path::new("/tmp").join(format!(
            "ns-zoom-fixture-{}-{root_count}",
            std::process::id()
        ));
        match std::fs::DirBuilder::new().mode(0o700).create(&candidate) {
            Ok(()) => {
                created = Some(candidate);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("create private fixture directory"),
        }
    }
    let path = created.ok_or("exhausted fixture directory candidates")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| "set private fixture directory")?;
    let descriptor = rustix::fs::open(
        &path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .map(std::fs::File::from)
    .map_err(|_| "open fixture directory")?;
    let opened = descriptor
        .metadata()
        .map_err(|_| "stat fixture directory")?;
    let created = std::fs::metadata(&path).map_err(|_| "stat created directory")?;
    assert_eq!((opened.dev(), opened.ino()), (created.dev(), created.ino()));
    assert_eq!(opened.permissions().mode() & 0o777, 0o700);
    Ok((path, descriptor))
}
