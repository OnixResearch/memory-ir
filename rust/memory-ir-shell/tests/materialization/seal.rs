#[test]
fn sealed_exact_scope_uses_pinned_animus_and_kamacite_contracts() -> super::fixtures::TestResult {
    let state = super::fixtures::session()?;
    let command = super::fixtures::command(&state)?;
    let operation =
        neural_stream_memory_ir_shell::materialization::operation_identity(command.step)
            .map_err(|error| format!("{error:?}"))?;
    let plan = super::seal_fixture::prepare(command, &[operation])?;
    let unit = super::seal_fixture::commit(&plan)?;
    let facts = super::seal_fixture::bind(&unit, command).map_err(|error| format!("{error:?}"))?;
    let permit =
        neural_stream_memory_ir_core::materialization::quiescence::authorize(&state, facts)
            .map_err(|error| format!("{error:?}"))?;
    assert_eq!(permit.command(), command);
    assert_eq!(permit.valid_until(), 110);
    assert_ne!(permit.decision(), super::fixtures::id(0));
    Ok(())
}

#[test]
fn preparing_units_and_excess_operation_scope_are_rejected() -> super::fixtures::TestResult {
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    let fence = neural_stream_memory_ir_shell::materialization::operation_identity(command.step)
        .map_err(|error| format!("{error:?}"))?;
    let disable = neural_stream_memory_ir_shell::materialization::operation_identity(
        super::fixtures::Step::DisableAdapter,
    )
    .map_err(|error| format!("{error:?}"))?;
    let plan = super::seal_fixture::prepare(command, std::slice::from_ref(&fence))?;
    let mismatch = neural_stream_memory_ir_shell::materialization::BindingFailure::SealMismatch;
    assert_eq!(
        super::seal_fixture::bind(plan.unit(), command),
        Err(mismatch)
    );
    let excessive =
        super::seal_fixture::commit(&super::seal_fixture::prepare(command, &[fence, disable])?)?;
    assert_eq!(
        super::seal_fixture::bind(&excessive, command),
        Err(mismatch)
    );
    Ok(())
}

#[test]
fn every_command_identity_is_content_bound_and_cross_scope_seals_fail()
-> super::fixtures::TestResult {
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    let operation =
        neural_stream_memory_ir_shell::materialization::operation_identity(command.step)
            .map_err(|error| format!("{error:?}"))?;
    let unit = super::seal_fixture::commit(&super::seal_fixture::prepare(command, &[operation])?)?;
    let binding = neural_stream_memory_ir_shell::materialization::binding_identity(command);
    for index in 0..10 {
        let mut wrong = command;
        let fields = [
            &mut wrong.scope.request.identity,
            &mut wrong.scope.request.snapshot.epoch,
            &mut wrong.scope.request.snapshot.identity,
            &mut wrong.scope.request.snapshot.policy,
            &mut wrong.scope.request.cohort,
            &mut wrong.scope.request.resources,
            &mut wrong.scope.request.budget,
            &mut wrong.scope.manifest,
            &mut wrong.scope.fallback.identity,
            &mut wrong.scope.fallback.disable_verification,
        ];
        *fields[index] = super::fixtures::id(99);
        assert_ne!(
            neural_stream_memory_ir_shell::materialization::binding_identity(wrong),
            binding
        );
        assert_eq!(
            super::seal_fixture::bind(&unit, wrong),
            Err(neural_stream_memory_ir_shell::materialization::BindingFailure::SealMismatch)
        );
    }
    Ok(())
}

#[test]
fn step_prior_receipt_and_fallback_kind_have_distinct_bindings() -> super::fixtures::TestResult {
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    let binding = neural_stream_memory_ir_shell::materialization::binding_identity(command);
    let mut alternatives = [command; 3];
    alternatives[0].step = super::fixtures::Step::DisableAdapter;
    alternatives[1].previous = Some(super::fixtures::id(98));
    alternatives[2].scope.fallback.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    for changed in alternatives {
        assert_ne!(
            neural_stream_memory_ir_shell::materialization::binding_identity(changed),
            binding
        );
    }
    let mut operations = Vec::with_capacity(3);
    for step in [
        super::fixtures::Step::FenceRoutes,
        super::fixtures::Step::DisableAdapter,
        super::fixtures::Step::ObserveFallback,
    ] {
        operations.push(
            neural_stream_memory_ir_shell::materialization::operation_identity(step)
                .map_err(|error| format!("{error:?}"))?,
        );
    }
    operations.sort();
    operations.dedup();
    assert_eq!(operations.len(), 3);
    Ok(())
}

#[test]
fn every_external_seal_binding_claim_must_match() -> super::fixtures::TestResult {
    // Pins each independently checked external-seal binding claim.
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    let operation =
        neural_stream_memory_ir_shell::materialization::operation_identity(command.step)
            .map_err(|error| format!("{error:?}"))?;
    for field in [
        super::seal_fixture::MismatchedField::DurableBinding,
        super::seal_fixture::MismatchedField::Session,
        super::seal_fixture::MismatchedField::Dispatch,
        super::seal_fixture::MismatchedField::Resource,
        super::seal_fixture::MismatchedField::AdapterCohort,
        super::seal_fixture::MismatchedField::ResourceProfile,
        super::seal_fixture::MismatchedField::ResourceBudget,
    ] {
        let plan = super::seal_fixture::prepare_with_mismatch(
            command,
            std::slice::from_ref(&operation),
            Some(field),
        )?;
        let unit = super::seal_fixture::commit(&plan)?;
        assert_eq!(
            super::seal_fixture::bind(&unit, command),
            Err(neural_stream_memory_ir_shell::materialization::BindingFailure::SealMismatch),
            "{field:?}"
        );
    }
    Ok(())
}

#[test]
fn terminal_seal_state_with_receipt_is_rejected() -> super::fixtures::TestResult {
    // Pins rejection of a cancelled unit that retains its committed receipt.
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    let operation =
        neural_stream_memory_ir_shell::materialization::operation_identity(command.step)
            .map_err(|error| format!("{error:?}"))?;
    let plan = super::seal_fixture::prepare(command, &[operation])?;
    let sealed = super::seal_fixture::commit(&plan)?;
    let cancelled = animus_session_core::runtime_authority_seal::transition_runtime_authority_unit(
        &sealed,
        animus_session_core::runtime_authority_seal::RuntimeAuthorityTransition::Cancel,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        cancelled.state(),
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Cancelled
    );
    assert_eq!(
        cancelled.seal_receipt_identity(),
        sealed.seal_receipt_identity()
    );
    assert_eq!(
        super::seal_fixture::bind(&cancelled, command),
        Err(neural_stream_memory_ir_shell::materialization::BindingFailure::SealMismatch)
    );
    Ok(())
}

fn expected_binding_identity(command: super::fixtures::Command) -> String {
    let request = command.scope.request;
    let fields = [
        request.identity,
        request.snapshot.epoch,
        request.snapshot.identity,
        request.snapshot.policy,
        request.cohort,
        request.resources,
        request.budget,
        command.scope.manifest,
        command.scope.fallback.identity,
        command.scope.fallback.disable_verification,
    ];
    let step = match command.step {
        super::fixtures::Step::FenceRoutes => 1_u8,
        super::fixtures::Step::DisableAdapter => 2,
        super::fixtures::Step::ObserveFallback => 3,
    };
    let fallback = match command.scope.fallback.kind {
        neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory => 1_u8,
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase => 2,
    };
    let mut hasher = blake3::Hasher::new_derive_key("neural-stream parametric quiescence v1");
    for field in fields {
        hasher.update(&field.digest_bytes());
    }
    hasher.update(&[step, fallback, u8::from(command.previous.is_some())]);
    if let Some(previous) = command.previous {
        hasher.update(&previous.digest_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

#[test]
fn fallback_binding_tags_have_stable_explicit_values() -> super::fixtures::TestResult {
    // Pins the content-identity tags rather than only their pairwise distinction.
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::binding_identity(command),
        expected_binding_identity(command)
    );
    let mut immutable = command;
    immutable.scope.fallback.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::binding_identity(immutable),
        expected_binding_identity(immutable)
    );
    Ok(())
}

#[test]
fn step_binding_tags_have_stable_explicit_values() -> super::fixtures::TestResult {
    // Pins each quiescence step's content-identity tag, not only the fixture's step.
    let command = super::fixtures::command(&super::fixtures::session()?)?;
    for step in [
        super::fixtures::Step::FenceRoutes,
        super::fixtures::Step::DisableAdapter,
        super::fixtures::Step::ObserveFallback,
    ] {
        let mut stepped = command;
        stepped.step = step;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::binding_identity(stepped),
            expected_binding_identity(stepped)
        );
    }
    Ok(())
}
