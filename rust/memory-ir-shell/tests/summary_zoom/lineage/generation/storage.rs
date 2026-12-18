#[path = "storage/current.rs"]
mod current;
#[path = "storage/denials.rs"]
mod denials;
#[path = "storage/fixture.rs"]
mod fixture;

use std::os::unix::fs::PermissionsExt;

fn reject_unsafe_inputs(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
) -> Result<(), &'static str> {
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            "expired.fixture",
            source,
            neural_stream_memory_ir_core::summary_zoom::storage::Authority {
                current_time: 200,
                ..fixture::authority()
            },
            &mut current::ReviewAdapter::new(directory, "expired.fixture", source)?
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied)
    ));
    let cache = [
        neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: fixture::facts(
                b"unwitnessed cache",
                neural_stream_memory_ir_core::summary_zoom::storage::Rights::Synthetic,
                neural_stream_memory_ir_core::summary_zoom::storage::Status::DerivedCurrent,
            ),
            bytes: b"unwitnessed cache",
        },
    ];
    let unlinked = neural_stream_memory_ir_shell::summary_zoom::storage::Fixture {
        sources: source.sources,
        summary: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: source.summary.facts,
            bytes: source.summary.bytes,
        },
        manifest: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: source.manifest.facts,
            bytes: source.manifest.bytes,
        },
        caches: &cache,
    };
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            "cache.fixture",
            &unlinked,
            fixture::authority(),
            &mut current::ReviewAdapter::new(directory, "cache.fixture", &unlinked)?
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Invalid)
    ));
    assert_eq!(
        std::fs::read_dir(path)
            .map_err(|_| "list denied root")?
            .count(),
        0
    );
    Ok(())
}

fn reject_unsafe_destination(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
) -> Result<(), &'static str> {
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            "../traversal.fixture",
            source,
            fixture::authority(),
            &mut current::ReviewAdapter::new(directory, "../traversal.fixture", source)?
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Invalid)
    ));
    let sentinel = path.join("sentinel.txt");
    std::fs::write(&sentinel, b"not an export").map_err(|_| "write test sentinel")?;
    std::os::unix::fs::symlink(&sentinel, path.join("fixture-link.fixture"))
        .map_err(|_| "make test symlink")?;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::storage::export(
            directory,
            "fixture-link.fixture",
            source,
            fixture::authority(),
            &mut current::ReviewAdapter::new(directory, "fixture-link.fixture", source)?
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Uncertain)
    ));
    assert_eq!(
        std::fs::read(sentinel).map_err(|_| "read test sentinel")?,
        b"not an export"
    );
    Ok(())
}

fn observed_export(
    path: &std::path::Path,
    receipt: &neural_stream_memory_ir_shell::summary_zoom::storage::Receipt,
) -> Result<(), &'static str> {
    let stored = std::fs::read(path.join("synthetic.fixture")).map_err(|_| "read approved file")?;
    assert_eq!(fixture::id(&stored), receipt.fixture_identity);
    assert!(stored.windows(5).any(|window| window == b"alpha"));
    assert!(stored.windows(4).any(|window| window == b"beta"));
    assert!(
        stored
            .windows(b"original untrusted note".len())
            .any(|window| window == b"original untrusted note")
    );
    let reopened = std::fs::File::open(path.join("synthetic.fixture"))
        .map_err(|_| "reopen after dropping directory capability")?;
    assert_eq!(
        reopened
            .metadata()
            .map_err(|_| "metadata")?
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    Ok(())
}

fn explicitly_cleared_derivative(
    directory: &std::fs::File,
    path: &std::path::Path,
    source: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
) -> Result<(), &'static str> {
    // This test supplies a reviewed fact; its fixture ID is not independent
    // proof that any third-party rights have actually been cleared.
    let reviewed_sources: Vec<_> = source
        .sources
        .iter()
        .map(
            |entry| neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
                facts: neural_stream_memory_ir_core::summary_zoom::storage::Item {
                    rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
                    ..entry.facts
                },
                bytes: entry.bytes,
            },
        )
        .collect();
    let cleared = neural_stream_memory_ir_shell::summary_zoom::storage::Fixture {
        sources: &reviewed_sources,
        summary: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: neural_stream_memory_ir_core::summary_zoom::storage::Item {
                rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
                ..source.summary.facts
            },
            bytes: source.summary.bytes,
        },
        manifest: neural_stream_memory_ir_shell::summary_zoom::storage::Entry {
            facts: neural_stream_memory_ir_core::summary_zoom::storage::Item {
                rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
                ..source.manifest.facts
            },
            bytes: source.manifest.bytes,
        },
        caches: &[],
    };
    let receipt = neural_stream_memory_ir_shell::summary_zoom::storage::export(
        directory,
        "cleared.fixture",
        &cleared,
        fixture::authority(),
        &mut current::ReviewAdapter::new(directory, "cleared.fixture", &cleared)?,
    )
    .map_err(|_| "explicitly cleared derivative rejected")?;
    let exported = path.join("cleared.fixture");
    let stored = std::fs::read(&exported).map_err(|_| "read cleared derivative")?;
    assert_eq!(fixture::id(&stored), receipt.fixture_identity);
    assert_eq!(
        std::fs::metadata(exported)
            .map_err(|_| "stat cleared derivative")?
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    Ok(())
}

// r[verify summary_zoom.storage.synthetic_cohort_is_committed]
#[test]
fn approved_generated_summary_is_durably_exported_and_read_back() -> Result<(), &'static str> {
    fixture::with_generated_summary(|source| {
        let (path, directory) = fixture::root()?;
        reject_unsafe_inputs(&directory, &path, source)?;
        reject_unsafe_destination(&directory, &path, source)?;
        let receipt = neural_stream_memory_ir_shell::summary_zoom::storage::export(
            &directory,
            "synthetic.fixture",
            source,
            fixture::authority(),
            &mut current::ReviewAdapter::new(&directory, "synthetic.fixture", source)?,
        )
        .map_err(|_| "export approved generated summary")?;
        explicitly_cleared_derivative(&directory, &path, source)?;
        assert!(matches!(
            neural_stream_memory_ir_shell::summary_zoom::storage::export(
                &directory,
                "synthetic.fixture",
                source,
                fixture::authority(),
                &mut current::ReviewAdapter::new(&directory, "synthetic.fixture", source)?
            ),
            Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Uncertain)
        ));
        drop(directory);
        observed_export(&path, &receipt)?;
        std::fs::remove_dir_all(path).map_err(|_| "remove own fixture test directory")?;
        Ok(())
    })
}
