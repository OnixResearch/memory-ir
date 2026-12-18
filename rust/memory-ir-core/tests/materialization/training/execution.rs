pub fn facts(
    plan: &super::build_fixtures::Request,
) -> neural_stream_memory_ir_core::materialization::training::execution::Facts {
    let draft = plan.request().bindings();
    neural_stream_memory_ir_core::materialization::training::execution::Facts {
        scope: super::build_fixtures::scope(),
        build: draft.build,
        outputs: draft.output,
        approved_limits: draft.limits,
        inputs_verified: true,
        purpose:
            neural_stream_memory_ir_core::materialization::training::execution::Purpose::Execute,
        profile: draft.services.authority_scope,
        decision: super::build_fixtures::id(70),
        allowed: true,
        observed_at: 101,
        now: 101,
        valid_until: 102,
    }
}

#[test]
fn fresh_grant_preserves_the_owned_request() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let facts = facts(&plan);
    let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
        plan.clone(),
        facts.scope,
        facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(permit.plan(), &plan);
    assert_eq!(permit.facts(), facts);
    assert_eq!(
        permit.plan().status(),
        neural_stream_memory_ir_core::materialization::AdapterStatus::Planned
    );
    Ok(())
}

#[test]
fn unchanged_decision_cannot_extend_planning_expiry() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let mut current = facts(&plan);
    current.decision = plan.readiness().authority_decision;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan.clone(),
            current.scope,
            current
        )
        .unwrap_err(),
        neural_stream_memory_ir_core::materialization::training::execution::Error::Time
    );
    current.valid_until = plan.readiness().valid_until;
    current.observed_at = plan.readiness().current_time;
    current.now = current.observed_at;
    assert!(
        neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan,
            current.scope,
            current
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn a_new_decision_may_supply_its_own_expiry() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let current = facts(&plan);
    let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
        plan.clone(),
        current.scope,
        current,
    )
    .map_err(|error| format!("{error:?}"))?;
    let mut changed = current;
    changed.decision = super::build_fixtures::id(91);
    changed.valid_until = changed.valid_until.saturating_add(1);
    assert!(
        neural_stream_memory_ir_core::materialization::training::execution::refresh(
            permit, changed
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn planning_read_and_unknown_purposes_cannot_dispatch() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for purpose in [
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Plan,
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Inspect,
        neural_stream_memory_ir_core::materialization::training::execution::Purpose::Unknown,
    ] {
        let facts = neural_stream_memory_ir_core::materialization::training::execution::Facts {
            purpose,
            ..facts(&plan)
        };
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                facts.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Authority
        );
    }
    assert!(
        neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan.clone(),
            facts(&plan).scope,
            facts(&plan)
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn all_native_bindings_remain_exact() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let original = facts(&plan);
    for index in 0..9 {
        let mut facts = original;
        let fields = [
            &mut facts.build.derivation,
            &mut facts.build.input_closure,
            &mut facts.build.platform,
            &mut facts.build.toolchains,
            &mut facts.build.sandbox,
            &mut facts.build.environment,
            &mut facts.build.store,
            &mut facts.build.realizer,
            &mut facts.build.outputs,
        ];
        *fields[index] = super::build_fixtures::id(99);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Inputs
        );
    }
    assert!(
        neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan,
            original.scope,
            original
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn stale_inputs_scope_and_network_are_rejected() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let original = facts(&plan);
    let mut stale = original;
    stale.inputs_verified = false;
    let mut scope = original;
    scope.scope.worker = super::build_fixtures::id(99);
    let mut network = original;
    network.build.network_allowed = true;
    for facts in [stale, scope, network] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Inputs
        );
    }
    let mut invalid = original.scope;
    invalid.invocation = super::build_fixtures::id(0);
    assert!(matches!(
        neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan, invalid, original
        ),
        Err(neural_stream_memory_ir_core::materialization::training::execution::Error::Scope(_))
    ));
    Ok(())
}

#[test]
fn every_limit_and_schema_must_be_approved() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let original = facts(&plan);
    for index in 0..6 {
        let mut facts = original;
        let fields = [
            &mut facts.approved_limits.steps,
            &mut facts.approved_limits.wall_ms,
            &mut facts.approved_limits.memory_bytes,
            &mut facts.approved_limits.dataset_bytes,
            &mut facts.approved_limits.tensor_bytes,
            &mut facts.approved_limits.log_bytes,
        ];
        *fields[index] = 0;
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Contract
        );
    }
    for index in 0..2 {
        let mut facts = original;
        let fields = [
            &mut facts.outputs.tensor_format,
            &mut facts.outputs.transcript_schema,
        ];
        *fields[index] = super::build_fixtures::id(99);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Contract
        );
    }
    Ok(())
}

#[test]
fn authority_denial_and_time_boundaries_fail_closed() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let original = facts(&plan);
    for facts in [
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            allowed: false,
            ..original
        },
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            profile: super::build_fixtures::id(99),
            ..original
        },
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            decision: super::build_fixtures::id(0),
            ..original
        },
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Authority
        );
    }
    for facts in [
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            observed_at: 99,
            ..original
        },
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            observed_at: 102,
            ..original
        },
        neural_stream_memory_ir_core::materialization::training::execution::Facts {
            now: 102,
            ..original
        },
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::authorize(
                plan.clone(),
                original.scope,
                facts
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Time
        );
    }
    Ok(())
}
