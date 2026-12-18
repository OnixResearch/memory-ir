// r[verify parametric_memory.reuse]
#[test]
fn real_directory_reads_return_complete_hashed_buffers() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("complete")?;
    let mut case = super::read_fixture::case()?;
    let access = super::disk_fixture::access();
    let checkpoints = std::rc::Rc::clone(&access.checkpoints);
    let mut reader = files.reader(&case, access)?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(attempt.failure, None);
    let accepted = attempt.accepted.ok_or("accepted")?;
    assert_eq!(accepted.products()[0], b"opaque tensor bytes");
    assert_eq!(accepted.products()[1], b"opaque transcript bytes");
    assert_eq!(reader.file_failure(), None);
    assert!(checkpoints.get() >= 6);
    files.finish()
}

// Pins both registration rejection reasons and their exact diagnostic.
#[test]
fn local_reader_requires_a_directory_and_two_distinct_registered_leaves()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("registration-guards")?;
    let case = super::read_fixture::case()?;
    let entries = super::disk_fixture::entries(&case)?;
    let file = std::fs::File::open(files.path.join("tensor")).map_err(|error| error.to_string())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::build::LocalReader::new(
            file,
            entries,
            super::disk_fixture::access()
        )
        .err(),
        Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Registration)
    );

    let mut duplicate = super::disk_fixture::entries(&case)?;
    duplicate[1] = neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
        case.checked.inspection().observation().products[1],
        std::path::Path::new("tensor"),
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::build::LocalReader::new(
            files.root()?,
            duplicate,
            super::disk_fixture::access()
        )
        .err(),
        Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Registration)
    );
    files.finish()
}

// Pins clearing a prior filesystem diagnostic before the next read attempt.
#[test]
fn successful_retry_clears_the_previous_filesystem_diagnostic() -> super::native_fixture::TestResult
{
    let files = super::disk_fixture::Files::new("failure-reset")?;
    let mut case = super::read_fixture::case()?;
    std::fs::remove_file(files.path.join("tensor")).map_err(|error| error.to_string())?;
    let mut reader = files.reader(&case, super::disk_fixture::access())?;
    let failed = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        failed.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::Unavailable
            )
        )
    );
    assert_eq!(
        reader.file_failure(),
        Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Io)
    );

    files.write("tensor", b"opaque tensor bytes")?;
    case.facts(case.before, case.after);
    let succeeded = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(succeeded.failure, None);
    assert!(succeeded.accepted.is_some());
    assert_eq!(reader.file_failure(), None);
    files.finish()
}

// Pins the lease checkpoint after both product files have been read.
#[test]
fn final_batch_checkpoint_can_revoke_a_completed_read() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("final-checkpoint")?;
    let mut case = super::read_fixture::case()?;
    let mut access = super::disk_fixture::access();
    access.fail_at = Some(9);
    let checkpoints = std::rc::Rc::clone(&access.checkpoints);
    let mut reader = files.reader(&case, access)?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::AuthorityRevoked
            )
        )
    );
    assert_eq!(checkpoints.get(), 10);
    assert!(attempt.returned.is_none());
    assert_eq!(reader.file_failure(), None);
    files.finish()
}

// Pins the pre-open checkpoint before a registered file can set a filesystem error.
#[test]
fn revoked_lease_is_checked_before_opening_a_bad_leaf() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("preopen-checkpoint")?;
    let mut case = super::read_fixture::case()?;
    let tensor = files.path.join("tensor");
    std::fs::remove_file(&tensor).map_err(|error| error.to_string())?;
    std::os::unix::fs::symlink("transcript", &tensor).map_err(|error| error.to_string())?;
    let mut access = super::disk_fixture::access();
    access.fail_at = Some(1);
    let mut reader = files.reader(&case, access)?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::AuthorityRevoked
            )
        )
    );
    assert_eq!(reader.file_failure(), None);
    files.finish()
}

// Pins bounded allocation refusal without requiring a large physical allocation.
#[test]
fn unrepresentable_product_allocation_is_reported_before_reading()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("allocation-bound")?;
    let mut case = case_with_tensor_limit(u64::MAX - 2)?;
    let mut reader = files.reader(&case, super::disk_fixture::access())?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::Unavailable
            )
        )
    );
    assert_eq!(
        reader.file_failure(),
        Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Allocation)
    );
    files.finish()
}

// Pins subtraction-based remaining-byte bounds across a partial second chunk.
#[test]
fn product_read_does_not_exceed_its_probe_ceiling_on_a_second_chunk()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("second-chunk-bound")?;
    let mut case = case_with_tensor_limit(8_193)?;
    files.write("tensor", &vec![42; 8_199])?;
    let mut reader = files.reader(&case, super::disk_fixture::access())?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Domain(
                neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit
            )
        )
    );
    assert_eq!(
        attempt.returned.ok_or("bounded transfer")?.byte_counts,
        [8_194, 0]
    );
    assert_eq!(reader.file_failure(), None);
    files.finish()
}

#[test]
fn owner_leaf_admission_rejects_escapes_before_file_access() -> super::native_fixture::TestResult {
    let case = super::read_fixture::case()?;
    let reference = case.checked.inspection().observation().products[0];
    for path in [
        "",
        ".",
        "..",
        "../outside",
        "/outside",
        "a/b",
        "a/../tensor",
    ] {
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
                reference,
                std::path::Path::new(path)
            )
            .err(),
            Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Path)
        );
    }
    assert!(
        neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
            reference,
            std::path::Path::new("./tensor")
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn symlinks_hardlinks_directories_and_fifos_are_not_read_as_products()
-> super::native_fixture::TestResult {
    for kind in 0..4 {
        let files =
            super::disk_fixture::Files::new(["symlink", "hardlink", "directory", "fifo"][kind])?;
        let mut case = super::read_fixture::case()?;
        let path = files.path.join("tensor");
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
        match kind {
            0 => std::os::unix::fs::symlink("transcript", &path)
                .map_err(|error| error.to_string())?,
            1 => std::fs::hard_link(files.path.join("transcript"), &path)
                .map_err(|error| error.to_string())?,
            2 => std::fs::create_dir(&path).map_err(|error| error.to_string())?,
            _ => rustix::fs::mknodat(
                files.root()?,
                "tensor",
                rustix::fs::FileType::Fifo,
                rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
                0,
            )
            .map_err(|error| error.to_string())?,
        }
        let mut reader = files.reader(&case, super::disk_fixture::access())?;
        let attempt = neural_stream_memory_ir_shell::materialization::build::load(
            &mut case.evidence,
            &mut reader,
            &case.native.plan,
            &case.checked,
        );
        assert_eq!(
            attempt.failure,
            Some(
                neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                    super::native_fixture::PortFailure::Unavailable
                )
            )
        );
        assert!(attempt.accepted.is_none());
        assert!(reader.file_failure().is_some());
        assert_eq!(*case.trace.borrow(), ["evidence"]);
        files.finish()?;
    }
    Ok(())
}

#[test]
fn actual_changed_empty_and_excessive_files_never_pass_content_admission()
-> super::native_fixture::TestResult {
    let mut bytes = Vec::new();
    for mode in 0..3 {
        let files = super::disk_fixture::Files::new(["changed", "empty", "excessive"][mode])?;
        let mut case = super::read_fixture::case()?;
        let limit_bytes = case.native.plan.request().bindings().limits.tensor_bytes;
        bytes.clear();
        match mode {
            0 => bytes.extend_from_slice(b"changed"),
            1 => {}
            _ => bytes.resize(
                usize::try_from(limit_bytes.checked_add(100).ok_or("fixture overflow")?)
                    .map_err(|error| error.to_string())?,
                42,
            ),
        }
        files.write("tensor", &bytes)?;
        let mut reader = files.reader(&case, super::disk_fixture::access())?;
        let attempt = neural_stream_memory_ir_shell::materialization::build::load(
            &mut case.evidence,
            &mut reader,
            &case.native.plan,
            &case.checked,
        );
        assert!(attempt.accepted.is_none());
        assert!(attempt.failure.is_some());
        let observed = attempt.returned.ok_or("observed")?;
        if mode == 2 {
            assert_eq!(
                observed.byte_counts,
                [limit_bytes.checked_add(1).ok_or("fixture overflow")?, 0]
            );
            assert_eq!(observed.complete, [false, false]);
        }
        assert!(observed.byte_counts[0] <= limit_bytes.checked_add(1).ok_or("fixture overflow")?);
        files.finish()?;
    }
    Ok(())
}

// r[verify parametric_memory.boundary]
#[test]
fn lease_revocation_and_expiry_stop_before_or_between_file_operations()
-> super::native_fixture::TestResult {
    for (label, revoked_at) in [
        ("revoked-before", 0_usize),
        ("revoked-open", 2),
        ("revoked-read", 4),
    ] {
        let files = super::disk_fixture::Files::new(label)?;
        let mut case = super::read_fixture::case()?;
        let mut access = super::disk_fixture::access();
        access.fail_at = Some(revoked_at);
        let count = std::rc::Rc::clone(&access.checkpoints);
        let mut reader = files.reader(&case, access)?;
        let attempt = neural_stream_memory_ir_shell::materialization::build::load(
            &mut case.evidence,
            &mut reader,
            &case.native.plan,
            &case.checked,
        );
        assert_eq!(
            attempt.failure,
            Some(
                neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                    super::native_fixture::PortFailure::AuthorityRevoked
                )
            )
        );
        assert!(attempt.accepted.is_none());
        assert_eq!(
            count.get(),
            revoked_at.checked_add(1).ok_or("fixture overflow")?
        );
        assert_eq!(reader.file_failure(), None);
        files.finish()?;
    }
    let files = super::disk_fixture::Files::new("expired")?;
    let mut case = super::read_fixture::case()?;
    let mut access = super::disk_fixture::access();
    access.now = 110;
    let mut reader = files.reader(&case, access)?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::Timeout
            )
        )
    );
    assert!(attempt.accepted.is_none());
    files.finish()
}

#[test]
fn registering_a_different_product_does_not_borrow_the_read_permit()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("mapping")?;
    let mut case = super::read_fixture::case()?;
    let reference = neural_stream_memory_ir_core::materialization::build::Product {
        artifact: super::native_fixture::digest(b"other object"),
        ..case.checked.inspection().observation().products[0]
    };
    let mut entries = super::disk_fixture::entries(&case)?;
    entries[0] = neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
        reference,
        std::path::Path::new("tensor"),
    )
    .map_err(|error| format!("{error:?}"))?;
    let access = super::disk_fixture::access();
    let count = std::rc::Rc::clone(&access.checkpoints);
    let mut reader = neural_stream_memory_ir_shell::materialization::build::LocalReader::new(
        files.root()?,
        entries,
        access,
    )
    .map_err(|error| format!("{error:?}"))?;
    let attempt = neural_stream_memory_ir_shell::materialization::build::load(
        &mut case.evidence,
        &mut reader,
        &case.native.plan,
        &case.checked,
    );
    assert_eq!(
        attempt.failure,
        Some(
            neural_stream_memory_ir_shell::materialization::build::LoadError::Read(
                super::native_fixture::PortFailure::Unavailable
            )
        )
    );
    assert_eq!(
        reader.file_failure(),
        Some(neural_stream_memory_ir_shell::materialization::build::FileFailure::Mapping)
    );
    assert_eq!(count.get(), 0);
    files.finish()
}

fn case_with_tensor_limit(
    tensor_bytes: u64,
) -> super::native_fixture::TestResult<super::read_fixture::Case> {
    let mut native = super::native_fixture::case()?;
    let mut draft = native.plan.request().bindings().clone();
    draft.limits.tensor_bytes = tensor_bytes;
    let policy = neural_stream_memory_ir_core::materialization::training::Policy {
        identity: draft.inputs.policy,
        limits: draft.limits,
    };
    let request = neural_stream_memory_ir_core::materialization::training::admit(draft, policy)
        .map_err(|error| format!("{error:?}"))?;
    let projection = neural_stream_memory_ir_shell::materialization::training::project(&request)
        .map_err(|error| format!("{error:?}"))?;
    let facts = super::training_fixtures::facts(&request, projection.binding);
    native.plan = neural_stream_memory_ir_core::materialization::training::plan(
        request,
        projection.binding,
        facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    native.scope.training = native.plan.binding();
    super::read_fixture::with_products(
        native,
        [
            b"opaque tensor bytes".to_vec(),
            b"opaque transcript bytes".to_vec(),
        ],
    )
}
