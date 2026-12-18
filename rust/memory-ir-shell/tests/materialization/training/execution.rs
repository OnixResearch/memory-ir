struct Host {
    facts: Result<
        neural_stream_memory_ir_core::materialization::training::execution::Facts,
        super::native_fixture::PortFailure,
    >,
    outcome: Result<&'static str, super::native_fixture::PortFailure>,
    calls: Vec<&'static str>,
}

impl neural_stream_memory_ir_shell::materialization::training::execution::ExecutionPort for Host {
    type Observation = &'static str;

    fn current_facts(
        &mut self,
        _plan: &super::native_fixture::Plan,
        _scope: super::native_fixture::Scope,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::training::execution::Facts,
        super::native_fixture::PortFailure,
    > {
        self.calls.push("admission");
        self.facts
    }

    fn dispatch(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::training::execution::Permit,
    ) -> Result<Self::Observation, super::native_fixture::PortFailure> {
        assert_eq!(permit.plan().binding(), permit.facts().scope.training);
        assert_eq!(
            permit.facts().purpose,
            neural_stream_memory_ir_core::materialization::training::execution::Purpose::Execute
        );
        self.calls.push("dispatch");
        self.outcome
    }
}

fn host(case: &super::native_fixture::Case) -> Host {
    let draft = case.plan.request().bindings();
    assert_eq!(case.plan.binding(), case.scope.training);
    assert!(!draft.build.network_allowed);
    Host {
        facts: Ok(neural_stream_memory_ir_core::materialization::training::execution::Facts {
            scope: case.scope,
            build: draft.build,
            outputs: draft.output,
            approved_limits: draft.limits,
            inputs_verified: true,
            purpose: neural_stream_memory_ir_core::materialization::training::execution::Purpose::Execute,
            profile: draft.services.authority_scope,
            decision: super::training_fixtures::id(70),
            allowed: true,
            observed_at: 101,
            now: 101,
            valid_until: 102,
        }),
        outcome: Ok("untrusted outcome, not a witness"),
        calls: Vec::new(),
    }
}

#[test]
fn fresh_admission_precedes_exactly_one_dispatch() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let mut port = host(&case);
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut port, case.plan, case.scope
        ),
        Ok("untrusted outcome, not a witness")
    );
    assert_eq!(port.calls, ["admission", "dispatch"]);
    Ok(())
}

#[test]
fn wrong_purposes_never_dispatch() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    for purpose in [
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Plan,
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Inspect,
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Unknown,
    ] {
        let mut port = host(&case);
        port.facts.as_mut().unwrap().purpose = purpose;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(&mut port, case.plan.clone(), case.scope),
            Err(neural_stream_memory_ir_shell::materialization::training::execution::Error::Domain(neural_stream_memory_ir_core::materialization::training::execution::Error::Authority))
        );
        assert_eq!(port.calls, ["admission"]);
    }
    Ok(())
}

#[test]
fn stale_inputs_and_expired_grants_never_dispatch() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let mut stale = host(&case);
    stale.facts.as_mut().unwrap().inputs_verified = false;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut stale,
            case.plan.clone(),
            case.scope
        ),
        Err(
            neural_stream_memory_ir_shell::materialization::training::execution::Error::Domain(
                neural_stream_memory_ir_core::materialization::training::execution::Error::Inputs
            )
        )
    );
    assert_eq!(stale.calls, ["admission"]);
    let mut expired = host(&case);
    expired.facts.as_mut().unwrap().now = 102;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut expired,
            case.plan,
            case.scope
        ),
        Err(
            neural_stream_memory_ir_shell::materialization::training::execution::Error::Domain(
                neural_stream_memory_ir_core::materialization::training::execution::Error::Time
            )
        )
    );
    assert_eq!(expired.calls, ["admission"]);
    Ok(())
}

#[test]
fn malformed_scope_and_binding_fail_before_port_access() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let mut port = host(&case);
    let mut scope = case.scope;
    scope.executable = super::training_fixtures::id(0);
    assert!(matches!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut port,
            case.plan.clone(),
            scope
        ),
        Err(
            neural_stream_memory_ir_shell::materialization::training::execution::Error::Domain(
                neural_stream_memory_ir_core::materialization::training::execution::Error::Scope(_)
            )
        )
    ));
    assert!(port.calls.is_empty());
    let binding = super::training_fixtures::id(99);
    let readiness = super::training_fixtures::facts(case.plan.request(), binding);
    let plan = neural_stream_memory_ir_core::materialization::training::plan(
        case.plan.request().clone(),
        binding,
        readiness,
    )
    .map_err(|error| format!("{error:?}"))?;
    scope.training = binding;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::execution::execute(
            &mut port, plan, scope
        ),
        Err(neural_stream_memory_ir_shell::materialization::training::execution::Error::Binding)
    );
    assert!(port.calls.is_empty());
    Ok(())
}

#[test]
fn projection_and_scope_binding_mismatches_remain_distinct() -> super::native_fixture::TestResult {
    // Pins each shell binding comparison before the core scope validator.
    let case = super::native_fixture::case()?;
    for mismatch_scope in [false, true] {
        let plan = if mismatch_scope {
            case.plan.clone()
        } else {
            let binding = super::training_fixtures::id(99);
            let readiness = super::training_fixtures::facts(case.plan.request(), binding);
            neural_stream_memory_ir_core::materialization::training::plan(
                case.plan.request().clone(),
                binding,
                readiness,
            )
            .map_err(|error| format!("{error:?}"))?
        };
        let mut scope = case.scope;
        if mismatch_scope {
            scope.training = super::training_fixtures::id(99);
        }
        let mut port = host(&case);
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(
                &mut port, plan, scope
            ),
            Err(
                neural_stream_memory_ir_shell::materialization::training::execution::Error::Binding
            )
        );
        assert!(port.calls.is_empty());
    }
    Ok(())
}

#[test]
fn port_failures_keep_their_phase_and_do_not_retry() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    for failure in [
        super::native_fixture::PortFailure::Unavailable,
        super::native_fixture::PortFailure::Timeout,
        super::native_fixture::PortFailure::Cancelled,
        super::native_fixture::PortFailure::AuthorityRevoked,
    ] {
        let mut admission = host(&case);
        admission.facts = Err(failure);
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(&mut admission, case.plan.clone(), case.scope),
            Err(neural_stream_memory_ir_shell::materialization::training::execution::Error::Admission(failure))
        );
        assert_eq!(admission.calls, ["admission"]);
        let mut dispatch = host(&case);
        dispatch.outcome = Err(failure);
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::execution::execute(&mut dispatch, case.plan.clone(), case.scope),
            Err(neural_stream_memory_ir_shell::materialization::training::execution::Error::Dispatch(failure))
        );
        assert_eq!(dispatch.calls, ["admission", "dispatch"]);
    }
    Ok(())
}
