fn reject_source(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
    changed: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    case: &str,
) -> Result<(), &'static str> {
    let mut entries = Vec::with_capacity(source.sources.len());
    entries.push(
        neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: changed,
            bytes: source.sources[0].bytes,
        },
    );
    entries.extend(source.sources.iter().skip(1).map(|entry| {
        neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: entry.facts,
            bytes: entry.bytes,
        }
    }));
    let fixture = neural_stream_memory_ir_shell::summary_zoom::storage::Fixture {
        sources: &entries,
        summary: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: source.summary.facts,
            bytes: source.summary.bytes,
        },
        manifest: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: source.manifest.facts,
            bytes: source.manifest.bytes,
        },
        caches: &[],
    };
    let leaf = format!("denied-{case}.fixture");
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            &leaf,
            &fixture,
            super::fixture::authority(),
            &mut super::current::ReviewAdapter::new(directory, &leaf, &fixture)?
        ),
        Err(
            neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied
                | neural_stream_memory_ir_shell::summary_zoom::storage::Error::GovernedOnly
        )
    ));
    assert!(!path.join(leaf).exists());
    Ok(())
}

fn reject_source_policy_changes(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
) -> Result<(), &'static str> {
    let first = source.sources[0].facts;
    for (case, changed) in [
        (
            "restricted",
            neural_stream_memory_ir_core::summary_zoom::storage::Item {
                sensitivity:
                    neural_stream_memory_ir_core::summary_zoom::storage::Sensitivity::Restricted,
                ..first
            },
        ),
        (
            "purge-eligible",
            neural_stream_memory_ir_core::summary_zoom::storage::Item {
                is_purge_eligible: true,
                ..first
            },
        ),
        (
            "rights-unknown",
            neural_stream_memory_ir_core::summary_zoom::storage::Item {
                rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Unknown,
                ..first
            },
        ),
        (
            "purged",
            neural_stream_memory_ir_core::summary_zoom::storage::Item {
                current: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Purged,
                ..first
            },
        ),
    ] {
        assert_ne!(changed, first);
        reject_source(directory, path, source, changed, case)?;
    }
    assert_eq!(
        std::fs::read_dir(path)
            .map_err(|_| "list private root")?
            .count(),
        0
    );
    Ok(())
}

fn reject_purge_eligible_summary(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
) -> Result<(), &'static str> {
    let purge_summary = neural_stream_memory_ir_shell::summary_zoom::storage::Fixture {
        sources: source.sources,
        summary: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: neural_stream_memory_ir_core::summary_zoom::storage::Item {
                is_purge_eligible: true,
                ..source.summary.facts
            },
            bytes: source.summary.bytes,
        },
        manifest: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: source.manifest.facts,
            bytes: source.manifest.bytes,
        },
        caches: &[],
    };
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            "purge-summary.fixture",
            &purge_summary,
            super::fixture::authority(),
            &mut super::current::ReviewAdapter::new(
                directory,
                "purge-summary.fixture",
                &purge_summary
            )?
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::GovernedOnly)
    ));
    assert_eq!(
        std::fs::read_dir(path)
            .map_err(|_| "list private root")?
            .count(),
        0
    );
    Ok(())
}

// r[verify summary_zoom.storage.restricted_summary_enters_a_tracked_fixture]
#[test]
fn restricted_and_purge_eligible_sources_never_touch_export_directory() -> Result<(), &'static str>
{
    super::fixture::with_generated_summary(|source| {
        let (path, directory) = super::fixture::root()?;
        reject_source_policy_changes(&directory, &path, source)?;
        reject_purge_eligible_summary(&directory, &path, source)?;
        std::fs::remove_dir_all(path).map_err(|_| "remove own fixture test directory")?;
        Ok(())
    })
}
