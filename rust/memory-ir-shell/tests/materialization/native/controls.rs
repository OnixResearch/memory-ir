#[test]
fn append_occurs_once_while_custody_surrounds_the_owned_call() -> super::native_fixture::TestResult
{
    let files = super::disk_fixture::Files::new("owned-once")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let admission = super::host_fixture::admission(&case, &context);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    let run = neural_stream_memory_ir_shell::materialization::training::execution::execute(
        &mut executor,
        case.plan.clone(),
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        run.capture().output().disposition,
        animus_std_check_exec::Disposition::Succeeded
    );
    assert_eq!(run.postcheck(), Ok(()));
    assert_eq!(
        std::fs::metadata(files.path.join("executions"))
            .map_err(|error| error.to_string())?
            .len(),
        1
    );
    assert_eq!(
        state.borrow().events,
        ["current", "acquire", "captured", "drop"]
    );
    assert!(!state.borrow().is_quarantined);
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut executor,
            case.plan,
            case.scope
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::execution::Error::Admission(
                super::native_fixture::PortFailure::Unavailable
            )
        )
    );
    assert_eq!(
        executor.failure(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::AlreadyUsed
        )
    );
    assert_eq!(
        std::fs::metadata(files.path.join("executions"))
            .map_err(|error| error.to_string())?
            .len(),
        1
    );
    files.finish()
}

#[test]
fn binary_capture_retains_request_and_hides_private_bytes_in_debug()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-binary")?;
    files.write("binary", b"owned-private\0\xff\n")?;
    let binary = files.path.join("binary");
    let binary = binary.to_str().ok_or("UTF-8 binary fixture")?;
    let case = super::native_fixture::case()?;
    let context =
        super::host_fixture::context(&case, &files.path, &["head", "-c", "16", binary], 1000, 64)?;
    let target = context.target();
    let admission = super::host_fixture::admission(&case, &context);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    let run = neural_stream_memory_ir_shell::materialization::training::execution::execute(
        &mut executor,
        case.plan.clone(),
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        run.capture().output().stdout.bytes,
        b"owned-private\0\xff\n"
    );
    assert_eq!(run.plan(), &case.plan);
    assert_eq!(run.admission().scope, case.scope);
    assert_eq!(run.admission().decision, super::training_fixtures::id(70));
    assert_eq!(run.context().target(), target);
    assert_eq!(
        target.descriptor.digest_bytes(),
        *blake3::hash(run.context().record()).as_bytes()
    );
    assert!(!format!("{run:?}").contains("owned-private"));
    assert!(!format!("{run:?}").contains("neural-product-test"));
    files.finish()
}

#[test]
fn nonzero_overflow_and_deadline_keep_actual_non_success_captures()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-failures")?;
    let case = super::native_fixture::case()?;
    let cases: &[(&[&str], u64, u32)] = &[
        (&["false"], 1000, 64),
        (&["head", "-c", "100", "/dev/zero"], 1000, 16),
        (&["sleep", "2"], 50, 64),
    ];
    for (argv, timeout_ms, stdout_bytes) in cases {
        let context =
            super::host_fixture::context(&case, &files.path, argv, *timeout_ms, *stdout_bytes)?;
        let admission = super::host_fixture::admission(&case, &context);
        let state = std::rc::Rc::clone(&admission.state);
        let mut executor =
            super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
        let run = neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut executor,
            case.plan.clone(),
            case.scope,
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_ne!(
            run.capture().output().disposition,
            animus_std_check_exec::Disposition::Succeeded
        );
        assert!(
            run.capture().output().stdout.bytes.len()
                <= usize::try_from(*stdout_bytes).map_err(|error| error.to_string())?
        );
        assert!(run.capture().observation().cleanup_complete);
        assert_eq!(
            state.borrow().events,
            ["current", "acquire", "captured", "drop"]
        );
    }
    files.finish()
}

#[test]
fn post_execution_revocation_retains_the_real_capture() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-post")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let mut admission = super::host_fixture::admission(&case, &context);
    admission.fail_complete = Some(super::native_fixture::PortFailure::AuthorityRevoked);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    let run = neural_stream_memory_ir_shell::materialization::training::execution::execute(
        &mut executor,
        case.plan,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        run.postcheck(),
        Err(super::native_fixture::PortFailure::AuthorityRevoked)
    );
    assert_eq!(
        run.capture().output().disposition,
        animus_std_check_exec::Disposition::Succeeded
    );
    assert_eq!(
        std::fs::metadata(files.path.join("executions"))
            .map_err(|error| error.to_string())?
            .len(),
        1
    );
    assert!(state.borrow().is_quarantined);
    files.finish()
}
