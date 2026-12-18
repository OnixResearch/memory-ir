#[test]
fn planning_alone_and_unverified_inputs_cannot_supply_execution_evidence(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let mut context = super::build_fixtures::context(&request);
    let witness = context.witness.ok_or("fixture witness missing")?;
    assert!(super::build_fixtures::inspect(
        &request,
        context,
        super::build_fixtures::observation()
    )
    .is_ok());
    for changed in [
        None,
        Some(
            neural_stream_memory_ir_core::materialization::build::Witness {
                inputs_verified: false,
                ..witness
            },
        ),
        Some(
            neural_stream_memory_ir_core::materialization::build::Witness {
                receipt: super::build_fixtures::id(0),
                ..witness
            },
        ),
        Some(
            neural_stream_memory_ir_core::materialization::build::Witness {
                observation: super::build_fixtures::id(0),
                ..witness
            },
        ),
    ] {
        context.witness = changed;
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::WitnessMismatch)
        );
    }
    Ok(())
}

#[test]
fn every_native_binding_must_match_the_execution_witness() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for index in 0..9 {
        let mut draft = request.request().bindings().clone();
        super::training_fixtures::change_build(&mut draft, index, super::build_fixtures::id(90));
        let mut context = super::build_fixtures::context(&request);
        context
            .witness
            .as_mut()
            .ok_or("fixture witness missing")?
            .build = draft.build;
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::WitnessMismatch)
        );
    }
    let mut context = super::build_fixtures::context(&request);
    context
        .witness
        .as_mut()
        .ok_or("fixture witness missing")?
        .build
        .network_allowed = true;
    assert_eq!(
        super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::WitnessMismatch)
    );
    Ok(())
}

#[test]
fn execution_evidence_cannot_change_resource_limits_or_output_schemas(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for index in 0..6 {
        let mut context = super::build_fixtures::context(&request);
        let witness = context.witness.as_mut().ok_or("fixture witness missing")?;
        super::training_fixtures::change_limit(&mut witness.limits, index, 999);
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::WitnessMismatch)
        );
    }
    for tensor in [false, true] {
        let mut context = super::build_fixtures::context(&request);
        let output = &mut context
            .witness
            .as_mut()
            .ok_or("fixture witness missing")?
            .outputs;
        if tensor {
            output.tensor_format = super::build_fixtures::id(90);
        } else {
            output.transcript_schema = super::build_fixtures::id(90);
        }
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::WitnessMismatch)
        );
    }
    Ok(())
}

#[test]
fn every_scope_dimension_rejects_zero_and_changed_execution_scope(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for index in 0..6 {
        let mut changed = super::build_fixtures::scope();
        let fields = [
            &mut changed.training,
            &mut changed.invocation,
            &mut changed.executable,
            &mut changed.builder,
            &mut changed.worker,
            &mut changed.store,
        ];
        *fields[index] = super::build_fixtures::id(0);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::build::check_context(
                &request,
                changed,
                super::build_fixtures::context(&request)
            ),
            Err(super::build_fixtures::Error::InvalidScope)
        );
        let mut context = super::build_fixtures::context(&request);
        context
            .witness
            .as_mut()
            .ok_or("fixture witness missing")?
            .scope = changed;
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::WitnessMismatch)
        );
    }
    Ok(())
}

#[test]
fn current_read_authority_is_separate_from_native_success() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let original = super::build_fixtures::context(&request);
    let authority = original.authority;
    assert!(super::build_fixtures::inspect(
        &request,
        original,
        super::build_fixtures::observation()
    )
    .is_ok());
    let mut denied = authority;
    denied.allowed = false;
    let mut misbound = authority;
    misbound.scope.worker = super::build_fixtures::id(90);
    let mut wrong_profile = authority;
    wrong_profile.profile = super::build_fixtures::id(90);
    let mut missing_decision = authority;
    missing_decision.decision = super::build_fixtures::id(0);
    for changed in [denied, misbound, wrong_profile, missing_decision] {
        let context = super::build_fixtures::Context {
            authority: changed,
            ..original
        };
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::AuthorityDenied)
        );
    }
    Ok(())
}

#[test]
fn future_and_exclusive_expiry_fail_but_last_valid_instant_passes(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for now in [99, 110, 111, i64::MIN, i64::MAX] {
        let mut context = super::build_fixtures::context(&request);
        context.authority.now = now;
        assert_eq!(
            super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::AuthorityTime)
        );
    }
    let mut context = super::build_fixtures::context(&request);
    context.authority.now = 109;
    assert!(super::build_fixtures::inspect(
        &request,
        context,
        super::build_fixtures::observation()
    )
    .is_ok());
    Ok(())
}
