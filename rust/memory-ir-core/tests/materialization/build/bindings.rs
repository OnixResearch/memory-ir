#[test]
fn a_different_complete_plan_cannot_borrow_the_old_native_scope(
) -> super::build_fixtures::TestResult {
    let old = super::build_fixtures::request()?;
    let mut draft = old.request().bindings().clone();
    draft.inputs.evaluation_plan = super::build_fixtures::id(90);
    let request = super::training_fixtures::admit(draft)?;
    let binding = super::build_fixtures::id(91);
    let facts = super::training_fixtures::facts(&request, binding);
    let changed =
        neural_stream_memory_ir_core::materialization::training::plan(request, binding, facts)
            .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        old.request().bindings().build,
        changed.request().bindings().build
    );
    assert_ne!(old.binding(), changed.binding());
    assert_eq!(
        super::build_fixtures::inspect(
            &changed,
            super::build_fixtures::context(&old),
            super::build_fixtures::observation()
        ),
        Err(super::build_fixtures::Error::InvalidScope)
    );
    Ok(())
}

#[test]
fn planning_readiness_is_not_reused_as_current_product_authority(
) -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    assert_eq!(plan.readiness().valid_until, 101);
    let mut context = super::build_fixtures::context(&plan);
    context.authority.now = 109;
    assert!(
        super::build_fixtures::inspect(&plan, context, super::build_fixtures::observation())
            .is_ok()
    );
    context.authority.allowed = false;
    assert_eq!(
        super::build_fixtures::inspect(&plan, context, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::AuthorityDenied)
    );
    Ok(())
}

#[test]
fn excessive_products_and_fabricated_unknown_receipts_fail_closed(
) -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let mut excessive = super::build_fixtures::observation();
    excessive.products.push(excessive.products[0]);
    assert_eq!(excessive.products.len(), 3);
    let mut unknown = super::build_fixtures::observation();
    unknown.outcome = neural_stream_memory_ir_core::materialization::build::Outcome::Unknown;
    for changed in [excessive, unknown] {
        assert_eq!(
            super::build_fixtures::inspect(&plan, super::build_fixtures::context(&plan), changed),
            Err(super::build_fixtures::Error::ObservationMismatch)
        );
    }
    Ok(())
}
