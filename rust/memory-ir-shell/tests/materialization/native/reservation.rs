// r[verify parametric_memory.replay_reservation]
#[test]
fn synchronized_marker_survives_drop_and_reopen() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-reopen")?;
    let id = super::training_fixtures::id(41);
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    let reserved = ledger.reserve(id).map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        reserved.report().disposition,
        durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized
    );
    assert_eq!(
        reserved.report().observations.last(),
        Some(&durable_file_publication::core::PhaseObservation::ParentSynchronized)
    );
    drop(reserved);
    drop(ledger);
    let mut reopened =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(
        matches!(reopened.reserve(id), Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Publication(report)) if matches!(report.disposition, durable_file_publication::core::PublicationDisposition::DestinationExists { .. }))
    );
    let leaf = blake3::Hash::from_bytes(id.digest_bytes())
        .to_hex()
        .to_string();
    assert_eq!(
        std::fs::read(files.path.join(&leaf)).map_err(|error| error.to_string())?,
        b"neural-execution-reservation-v1\n"
    );
    assert!(!files.path.join(format!(".{leaf}.stage")).exists());
    files.finish()
}

#[test]
fn any_existing_destination_denies_without_reading_or_replacing()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-existing")?;
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    for tag in 51..54 {
        let id = super::training_fixtures::id(tag);
        let leaf = blake3::Hash::from_bytes(id.digest_bytes())
            .to_hex()
            .to_string();
        let path = files.path.join(&leaf);
        match tag {
            51 => std::fs::write(&path, b"malformed"),
            52 => std::fs::create_dir(&path),
            _ => std::os::unix::fs::symlink("tensor", &path),
        }
        .map_err(|error| error.to_string())?;
        assert!(
            matches!(ledger.reserve(id), Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Publication(report)) if matches!(report.disposition, durable_file_publication::core::PublicationDisposition::DestinationExists { .. }))
        );
        assert!(!files.path.join(format!(".{leaf}.stage")).exists());
    }
    let file = blake3::Hash::from_bytes(super::training_fixtures::id(51).digest_bytes())
        .to_hex()
        .to_string();
    assert_eq!(
        std::fs::read(files.path.join(file)).map_err(|error| error.to_string())?,
        b"malformed"
    );
    assert_eq!(
        std::fs::read(files.path.join("tensor")).map_err(|error| error.to_string())?,
        b"opaque tensor bytes"
    );
    files.finish()
}

#[test]
fn abandoned_stage_is_not_reclaimed() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-abandoned")?;
    let id = super::training_fixtures::id(61);
    let leaf = blake3::Hash::from_bytes(id.digest_bytes())
        .to_hex()
        .to_string();
    files.write(&format!(".{leaf}.stage"), b"unresolved")?;
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(
        matches!(ledger.reserve(id), Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Publication(report)) if matches!(report.disposition, durable_file_publication::core::PublicationDisposition::NotCommitted { failure: durable_file_publication::core::PrimaryFailure::CollisionExhausted, .. }))
    );
    assert!(!files.path.join(&leaf).exists());
    assert_eq!(
        std::fs::read(files.path.join(format!(".{leaf}.stage")))
            .map_err(|error| error.to_string())?,
        b"unresolved"
    );
    files.finish()
}

#[test]
fn distinct_invocations_do_not_share_a_marker() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-distinct")?;
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(ledger.reserve(super::training_fixtures::id(71)).is_ok());
    assert!(ledger.reserve(super::training_fixtures::id(72)).is_ok());
    assert!(ledger.reserve(super::training_fixtures::id(71)).is_err());
    files.finish()
}

#[test]
fn regular_file_and_unsynchronizable_directory_are_rejected() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-directory")?;
    let file = std::fs::File::open(files.path.join("tensor")).map_err(|error| error.to_string())?;
    assert!(matches!(neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(file), Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Directory)));
    let descriptor = rustix::fs::open(
        &files.path,
        rustix::fs::OFlags::PATH | rustix::fs::OFlags::DIRECTORY | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|error| error.to_string())?;
    let mut unsupported =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            descriptor.into(),
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(
        matches!(unsupported.reserve(super::training_fixtures::id(79)), Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Publication(report)) if matches!(report.disposition, durable_file_publication::core::PublicationDisposition::NotCommitted { failure: durable_file_publication::core::PrimaryFailure::ParentSyncUnsupported, .. }))
    );
    assert_eq!(
        std::fs::read_dir(&files.path)
            .map_err(|error| error.to_string())?
            .count(),
        2
    );
    files.finish()
}

#[test]
fn simultaneous_handles_have_one_winner() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("reservation-race")?;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut handles = Vec::with_capacity(2);
    for _ in 0..2 {
        let mut ledger = neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(files.root()?).map_err(|error| format!("{error:?}"))?;
        let barrier = std::sync::Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            ledger.reserve(super::training_fixtures::id(81)).is_ok()
        }));
    }
    let mut wins = 0;
    for handle in handles {
        wins += u32::from(
            handle
                .join()
                .map_err(|_panic| "reservation thread panicked")?,
        );
    }
    assert_eq!(wins, 1);
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(ledger.reserve(super::training_fixtures::id(81)).is_err());
    files.finish()
}

#[test]
fn absent_invocation_is_refused_before_any_marker_is_written() -> super::native_fixture::TestResult
{
    let files = super::disk_fixture::Files::new("reservation-absent")?;
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert!(matches!(
        ledger.reserve(absent),
        Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::AbsentInvocation)
    ));
    assert_eq!(
        std::fs::read_dir(&files.path)
            .map_err(|error| error.to_string())?
            .count(),
        2
    );
    assert!(ledger.reserve(super::training_fixtures::id(91)).is_ok());
    assert_eq!(
        std::fs::read_dir(&files.path)
            .map_err(|error| error.to_string())?
            .count(),
        3
    );
    files.finish()
}
