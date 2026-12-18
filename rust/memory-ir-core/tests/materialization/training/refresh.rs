#[test]
fn lease_rejects_older_views_and_changed_expiry() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let original = super::training_execution::facts(&plan);
    let mut old = original;
    old.observed_at = 100;
    let mut extended = original;
    extended.valid_until = 103;
    for current in [old, extended] {
        let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
            plan.clone(),
            original.scope,
            original,
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::execution::refresh(
                permit, current
            )
            .unwrap_err(),
            neural_stream_memory_ir_core::materialization::training::execution::Error::Time
        );
    }
    let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
        plan,
        original.scope,
        original,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert!(
        neural_stream_memory_ir_core::materialization::training::execution::refresh(
            permit, original
        )
        .is_ok()
    );
    Ok(())
}
