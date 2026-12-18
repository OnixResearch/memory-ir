fn case(
    maximum_step_count: u64,
    has_exact_schema: bool,
) -> super::native_fixture::TestResult<super::read_fixture::Case> {
    let mut native = super::native_fixture::case()?;
    let mut draft = native.plan.request().bindings().clone();
    draft.limits.steps = maximum_step_count;
    draft.limits.log_bytes = 16_384;
    if has_exact_schema {
        draft.output = neural_stream_memory_ir_shell::materialization::scalar::output_contract();
    }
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
    assert_eq!(native.scope.training, projection.binding);
    assert_eq!(
        native.plan.request().bindings().limits.steps,
        maximum_step_count
    );
    super::read_fixture::with_products(
        native,
        [
            super::product_formats::TENSOR.to_vec(),
            super::product_formats::TRANSCRIPT.to_vec(),
        ],
    )
}

#[test]
fn acquired_pair_retains_bytes_and_checked_interpretation() -> super::native_fixture::TestResult {
    // The execution issuer and authority here remain controlled, synthetic hosts.
    let mut case = case(200, true)?;
    let loaded = case.load().accepted.ok_or("complete acquisition")?;
    let artifact = neural_stream_memory_ir_shell::materialization::scalar::interpret(
        &case.native.plan,
        loaded,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(artifact.decoded().parameters(), &[0.125, -0.0625]);
    assert_eq!(
        artifact.contents().products()[0],
        super::product_formats::TENSOR
    );
    assert_eq!(*case.trace.borrow(), ["evidence", "read", "evidence"]);
    assert_eq!(
        artifact.contents().evidence().inspection().scope().training,
        case.native.plan.binding()
    );
    Ok(())
}

#[test]
fn output_contract_and_work_ceilings_remain_bound_after_reads() -> super::native_fixture::TestResult
{
    let mut wrong_schema = case(200, false)?;
    let loaded = wrong_schema.load().accepted.ok_or("opaque acquisition")?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::interpret(
            &wrong_schema.native.plan,
            loaded
        )
        .err(),
        Some(neural_stream_memory_ir_shell::materialization::scalar::Error::OutputContract)
    );
    let mut short_budget = case(199, true)?;
    let loaded = short_budget.load().accepted.ok_or("opaque acquisition")?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::interpret(
            &short_budget.native.plan,
            loaded
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::scalar::Error::Domain(
                neural_stream_memory_ir_core::materialization::scalar::Error::ResourceLimit
            )
        )
    );
    Ok(())
}

#[test]
fn different_and_forged_plans_cannot_borrow_acquired_contents() -> super::native_fixture::TestResult
{
    for forged_binding in [false, true] {
        let mut original = case(200, true)?;
        let loaded = original.load().accepted.ok_or("opaque acquisition")?;
        let mut draft = original.native.plan.request().bindings().clone();
        draft.inputs.recipe.optimizer = super::training_fixtures::id(99);
        let policy = neural_stream_memory_ir_core::materialization::training::Policy {
            identity: draft.inputs.policy,
            limits: draft.limits,
        };
        let request = neural_stream_memory_ir_core::materialization::training::admit(draft, policy)
            .map_err(|error| format!("{error:?}"))?;
        let actual = neural_stream_memory_ir_shell::materialization::training::project(&request)
            .map_err(|error| format!("{error:?}"))?;
        assert_ne!(actual.binding, original.native.plan.binding());
        let binding = if forged_binding {
            original.native.plan.binding()
        } else {
            actual.binding
        };
        let facts = super::training_fixtures::facts(&request, binding);
        let plan =
            neural_stream_memory_ir_core::materialization::training::plan(request, binding, facts)
                .map_err(|error| format!("{error:?}"))?;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::interpret(&plan, loaded).err(),
            Some(neural_stream_memory_ir_shell::materialization::scalar::Error::Binding)
        );
    }
    Ok(())
}
