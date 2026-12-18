#[test]
fn admission_and_reservation_failures_do_not_spawn() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-denial")?;
    let case = super::native_fixture::case()?;
    for is_reservation in [false, true] {
        let context = super::host_fixture::appending_context(&case, &files.path)?;
        let mut admission = super::host_fixture::admission(&case, &context);
        if is_reservation {
            admission.fail_acquire = Some(super::native_fixture::PortFailure::AuthorityRevoked);
        } else {
            admission.fail_current = Some(super::native_fixture::PortFailure::Unavailable);
        }
        let state = std::rc::Rc::clone(&admission.state);
        let mut executor =
            super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(
                &mut executor,
                case.plan.clone(),
                case.scope
            )
            .err(),
            Some(if is_reservation {
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Dispatch(
                    super::native_fixture::PortFailure::AuthorityRevoked,
                )
            } else {
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Admission(
                    super::native_fixture::PortFailure::Unavailable,
                )
            })
        );
        assert_eq!(
            executor.failure(),
            Some(
                neural_stream_memory_ir_shell::materialization::training::native::Failure::Admission(
                    if is_reservation {
                        super::native_fixture::PortFailure::AuthorityRevoked
                    } else {
                        super::native_fixture::PortFailure::Unavailable
                    }
                )
            )
        );
        assert!(!files.path.join("executions").exists());
        assert_eq!(
            state.borrow().events.len(),
            if is_reservation { 2 } else { 1 }
        );
    }
    files.finish()
}

#[test]
fn changed_leased_facts_and_wrong_context_do_not_spawn() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-lease")?;
    let case = super::native_fixture::case()?;
    for is_wrong_target in [false, true] {
        let context = super::host_fixture::appending_context(&case, &files.path)?;
        let mut admission = super::host_fixture::admission(&case, &context);
        if is_wrong_target {
            admission.leased.target.descriptor = super::training_fixtures::id(99);
        } else {
            admission.leased.facts.allowed = false;
        }
        let state = std::rc::Rc::clone(&admission.state);
        let mut executor =
            super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(
                &mut executor,
                case.plan.clone(),
                case.scope
            )
            .err(),
            Some(
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Dispatch(
                    super::native_fixture::PortFailure::Unavailable
                )
            )
        );
        assert_eq!(
            executor.failure(),
            Some(if is_wrong_target {
                neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding
            } else {
                neural_stream_memory_ir_shell::materialization::training::native::Failure::Policy(
                    neural_stream_memory_ir_core::materialization::training::execution::Error::Authority,
                )
            })
        );
        assert!(!files.path.join("executions").exists());
        assert_eq!(state.borrow().is_quarantined, is_wrong_target);
        assert_eq!(
            state.borrow().events,
            [
                "current",
                "acquire",
                if is_wrong_target {
                    "uncertain"
                } else {
                    "not-started"
                },
                "drop"
            ]
        );
    }
    files.finish()
}

#[test]
fn cancellation_before_and_during_acquisition_never_spawns() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-cancel")?;
    let case = super::native_fixture::case()?;
    for is_during in [false, true] {
        let flag = super::host_fixture::cancellation();
        let context = super::host_fixture::appending_context(&case, &files.path)?;
        let mut admission = super::host_fixture::admission(&case, &context);
        if is_during {
            admission.cancel_on_acquire = Some(std::sync::Arc::clone(&flag));
        } else {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        let state = std::rc::Rc::clone(&admission.state);
        let mut executor = super::host_fixture::executor(context, admission, flag)?;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(
                &mut executor,
                case.plan.clone(),
                case.scope
            )
            .err(),
            Some(if is_during {
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Dispatch(
                    super::native_fixture::PortFailure::Cancelled,
                )
            } else {
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Admission(
                    super::native_fixture::PortFailure::Cancelled
                )
            })
        );
        assert!(!files.path.join("executions").exists());
        assert_eq!(state.borrow().is_quarantined, is_during);
        if is_during {
            assert_eq!(executor.failure(), Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Owner(animus_std_check_exec::ExecutorError::CancelledBeforeSpawn)));
        } else {
            assert!(state.borrow().events.is_empty());
        }
    }
    files.finish()
}

#[test]
fn wrong_current_context_is_rejected_before_custody() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-context")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let mut admission = super::host_fixture::admission(&case, &context);
    admission.current.target.descriptor = super::training_fixtures::id(99);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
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
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    assert_eq!(state.borrow().events, ["current"]);
    assert!(!files.path.join("executions").exists());
    files.finish()
}

#[test]
fn missing_program_and_failed_finalization_remain_separate() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-missing")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::context(
        &case,
        &files.path,
        &["neural-missing-fixture-program"],
        1000,
        64,
    )?;
    let mut admission = super::host_fixture::admission(&case, &context);
    admission.fail_complete = Some(super::native_fixture::PortFailure::Unavailable);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut executor,
            case.plan,
            case.scope
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::execution::Error::Dispatch(
                super::native_fixture::PortFailure::Unavailable
            )
        )
    );
    assert_eq!(
        executor.failure(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Owner(
                animus_std_check_exec::ExecutorError::ExecutableMissing
            )
        )
    );
    assert_eq!(
        executor.completion_failure(),
        Some(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        state.borrow().events,
        ["current", "acquire", "uncertain", "drop"]
    );
    assert!(state.borrow().is_quarantined);
    files.finish()
}

#[test]
fn command_selection_and_subject_drift_are_rejected() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-shape")?;
    let case = super::native_fixture::case()?;
    let config = super::host_fixture::configuration(&files.path, &["false"], 1000, 64);
    let selection = super::host_fixture::selection(&case, &["true"])?;
    assert!(matches!(neural_stream_memory_ir_shell::materialization::training::native::Context::new(config, selection, case.scope), Err(neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration)));
    let config = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    let selection = super::host_fixture::selection(&case, &["true"])?;
    let mut scope = case.scope;
    scope.training = super::training_fixtures::id(99);
    assert!(matches!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            config, selection, scope
        ),
        Err(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    ));
    files.finish()
}

#[test]
fn context_scope_mismatch_is_rejected_before_admission() -> super::native_fixture::TestResult {
    // Pins the native adapter's exact context-scope guard result.
    let files = super::disk_fixture::Files::new("owned-scope-guard")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let admission = super::host_fixture::admission(&case, &context);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    let mut scope = case.scope;
    scope.invocation = super::training_fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort::current_facts(
            &mut executor,
            &case.plan,
            scope,
        ),
        Err(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        executor.failure(),
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    assert!(state.borrow().events.is_empty());
    files.finish()
}

#[test]
fn projection_failure_retains_its_binding_diagnostic() -> super::native_fixture::TestResult {
    // Pins the diagnostic when an admitted request exceeds the shell codec's atom bound.
    let files = super::disk_fixture::Files::new("owned-projection-failure")?;
    let case = super::native_fixture::case()?;
    let mut draft = super::training_fixtures::draft()?;
    draft.inputs.sources[0].artifact =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("s".repeat(65_537))
            .map_err(|error| format!("{error:?}"))?;
    let request = super::training_fixtures::admit(draft)?;
    let binding = super::training_fixtures::id(99);
    let plan = neural_stream_memory_ir_core::materialization::training::plan(
        request.clone(),
        binding,
        super::training_fixtures::facts(&request, binding),
    )
    .map_err(|error| format!("{error:?}"))?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let admission = super::host_fixture::admission(&case, &context);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort::current_facts(
            &mut executor,
            &plan,
            case.scope,
        ),
        Err(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        executor.failure(),
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    files.finish()
}

#[test]
fn projected_plan_binding_mismatch_is_rejected_before_admission()
-> super::native_fixture::TestResult {
    // Pins projection-to-plan binding independently of the scope binding.
    let files = super::disk_fixture::Files::new("owned-projection-guard")?;
    let mut case = super::native_fixture::case()?;
    let request = case.plan.request().clone();
    let binding = super::training_fixtures::id(99);
    case.plan = neural_stream_memory_ir_core::materialization::training::plan(
        request.clone(),
        binding,
        super::training_fixtures::facts(&request, binding),
    )
    .map_err(|error| format!("{error:?}"))?;
    case.scope.training = binding;
    let argv = vec!["true".to_owned()];
    let selection = super::host_fixture::selection_with(&case.plan, "fixture", &argv, 1, true)?;
    let configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    let context = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration,
        selection,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    let admission = super::host_fixture::admission(&case, &context);
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort::current_facts(
            &mut executor,
            &case.plan,
            case.scope,
        ),
        Err(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        executor.failure(),
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    assert!(state.borrow().events.is_empty());
    files.finish()
}

#[test]
fn plan_scope_binding_mismatch_is_rejected_before_admission() -> super::native_fixture::TestResult {
    // Pins the supplied scope's training identity as its own guard condition.
    let files = super::disk_fixture::Files::new("owned-training-scope-guard")?;
    let case = super::native_fixture::case()?;
    let mut scope = case.scope;
    scope.training = super::training_fixtures::id(99);
    let request = case.plan.request().clone();
    let context_plan = neural_stream_memory_ir_core::materialization::training::plan(
        request.clone(),
        scope.training,
        super::training_fixtures::facts(&request, scope.training),
    )
    .map_err(|error| format!("{error:?}"))?;
    let argv = vec!["true".to_owned()];
    let selection = super::host_fixture::selection_with(&context_plan, "fixture", &argv, 1, true)?;
    let configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    let context = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration,
        selection,
        scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    let original_context = super::host_fixture::context(&case, &files.path, &["true"], 1000, 64)?;
    let mut admission = super::host_fixture::admission(&case, &original_context);
    admission.current.target = context.target();
    admission.current.facts.scope = scope;
    admission.leased = admission.current;
    let state = std::rc::Rc::clone(&admission.state);
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort::current_facts(
            &mut executor,
            &case.plan,
            scope,
        ),
        Err(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        executor.failure(),
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    assert!(state.borrow().events.is_empty());
    files.finish()
}

#[test]
fn dispatch_rechecks_scope_before_consuming_the_permit() -> super::native_fixture::TestResult {
    // Pins the lease boundary: a mismatched permit scope cannot acquire custody.
    let files = super::disk_fixture::Files::new("owned-dispatch-scope")?;
    let case = super::native_fixture::case()?;
    let context = super::host_fixture::appending_context(&case, &files.path)?;
    let admission = super::host_fixture::admission(&case, &context);
    let state = std::rc::Rc::clone(&admission.state);
    let mut scope = case.scope;
    scope.invocation = super::training_fixtures::id(99);
    let mut facts = admission.current.facts;
    facts.scope = scope;
    let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
        case.plan, scope, facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    let mut executor =
        super::host_fixture::executor(context, admission, super::host_fixture::cancellation())?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort::dispatch(
            &mut executor,
            permit,
        )
        .err(),
        Some(super::native_fixture::PortFailure::Unavailable)
    );
    assert_eq!(
        executor.failure(),
        Some(neural_stream_memory_ir_shell::materialization::training::native::Failure::Binding)
    );
    assert!(state.borrow().events.is_empty());
    assert!(!files.path.join("executions").exists());
    files.finish()
}
