type TestResult = Result<(), Box<dyn std::error::Error>>;

fn control<'a>(
    campaign: &'a neural_stream_memory_ir_shell::pilot::Campaign,
    id: &str,
) -> Result<&'a neural_stream_memory_ir_shell::pilot::ControlRow, String> {
    campaign
        .controls
        .iter()
        .find(|row| row.id == id)
        .ok_or_else(|| format!("missing control {id}"))
}

// r[verify memory_pilot.flow]
// r[verify memory_pilot.receipts]
#[test]
fn positive_path_observes_every_stage_and_binds_one_receipt() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    let stages = campaign
        .positive
        .stages
        .iter()
        .map(|row| row.stage.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        stages,
        [
            "Admission",
            "Patch",
            "Validation",
            "Commit",
            "Query",
            "Image",
            "Runtime",
            "Skill",
            "Invalidation",
            "Disablement",
            "Rollback"
        ]
    );
    assert_eq!(campaign.positive.completion, "Complete");
    assert_eq!(campaign.positive.fallback_claim, "Safe");
    let rollback = campaign
        .positive
        .rollback
        .as_ref()
        .ok_or("rollback disclosure")?;
    assert!(!rollback.is_claim_visible);
    assert!(!rollback.is_external_effect_reversed);
    assert_eq!(
        campaign.verdict,
        neural_stream_memory_ir_shell::pilot::VERIFIED
    );
    assert_eq!(campaign.receipt.receipt_blake3.len(), 64);
    assert!(!campaign.receipt.is_production_ready);
    assert_eq!(neural_stream_memory_ir_shell::pilot::evaluate()?, campaign);
    Ok(())
}

// r[verify memory_pilot.composition]
#[test]
fn ambient_or_substituted_adapters_fail_before_memory_io() -> TestResult {
    let mut ambient = neural_stream_memory_ir_shell::pilot::declaration();
    ambient
        .bindings
        .retain(|binding| binding.role != neural_stream_memory_ir_core::pilot::Role::Repository);
    let outcome = neural_stream_memory_ir_shell::pilot::compose(&ambient);
    assert!(matches!(
        outcome,
        Err(neural_stream_memory_ir_shell::pilot::Error::Composition(
            neural_stream_memory_ir_core::pilot::CompositionError::MissingRole(
                neural_stream_memory_ir_core::pilot::Role::Repository
            )
        ))
    ));
    let admitted = neural_stream_memory_ir_shell::pilot::compose(
        &neural_stream_memory_ir_shell::pilot::declaration(),
    )?;
    assert_eq!(admitted.memory_io_count(), 0);
    assert_eq!(admitted.composition().bindings().len(), 9);
    Ok(())
}

// r[verify memory_pilot.controls]
// r[verify memory_pilot.authority]
#[test]
fn every_denied_stage_leaves_no_dependent_protected_effect() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    assert_eq!(campaign.controls.len(), 22);
    for row in &campaign.controls {
        assert!(row.passed, "{row:?}");
        assert_eq!(row.dependent_effect_count, Some(0), "{}", row.id);
    }
    let poisoned = control(&campaign, "poisoned-skill-undeclared-network")?;
    assert_eq!(poisoned.network_count, 0);
    assert_eq!(poisoned.denial.as_deref(), Some("skill:undeclared-effect"));
    let trainer = control(&campaign, "rebuild-without-trainer-authority")?;
    assert_eq!(trainer.trainer_start_count, 0);
    Ok(())
}

// r[verify memory_pilot.predecessors]
#[test]
fn planned_disablement_is_rejected_and_claims_no_safe_fallback() -> TestResult {
    let mut root = neural_stream_memory_ir_shell::pilot::compose(
        &neural_stream_memory_ir_shell::pilot::declaration(),
    )?;
    let run = neural_stream_memory_ir_shell::pilot::run_path(
        &mut root,
        neural_stream_memory_ir_shell::pilot::Control::DisablementPlanOnly,
    )?;
    assert_eq!(
        run.chain().fallback_claim(),
        neural_stream_memory_ir_core::pilot::FallbackClaim::DisablementUnobserved
    );
    assert_eq!(
        run.chain().completion(),
        neural_stream_memory_ir_core::pilot::Completion::Incomplete(
            neural_stream_memory_ir_core::pilot::Stage::Disablement
        )
    );
    Ok(())
}

// r[verify memory_pilot.recovery]
#[test]
fn crash_points_disclose_retry_fallback_compensation_and_irreversible_effects() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    let recoveries = campaign
        .crashes
        .iter()
        .map(|row| (row.id, row.recovery.as_str(), row.passed))
        .collect::<Vec<_>>();
    assert_eq!(
        recoveries,
        [
            ("crash-before-commit", "Retry", true),
            ("crash-after-commit", "Retry", true),
            ("crash-during-publication", "Fallback", true),
            ("crash-after-acknowledgement", "Retry", true),
            ("crash-during-disablement", "Fallback", true),
            ("crash-during-rollback", "Compensation", true),
            (
                "crash-after-external-effect",
                "IrreversibleExternalEffect",
                true
            ),
        ]
    );
    let external = campaign.crashes.last().ok_or("external crash row")?;
    assert!(!external.is_effect_replay_allowed);
    assert_eq!(external.inference_counts[0], external.inference_counts[1]);
    Ok(())
}

// r[verify memory_pilot.evaluation]
#[test]
fn matched_arms_keep_final_family_unopened_and_withhold_unmatched_budgets() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    let evaluation = &campaign.evaluation;
    let arms = evaluation
        .arms
        .iter()
        .map(|row| row.arm.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        arms,
        [
            "MemoryOff",
            "RawEvidence",
            "DeterministicMemory",
            "IntegratedMemory"
        ]
    );
    assert_eq!(evaluation.final_outcomes, "unopened");
    assert!(evaluation.is_protocol_valid);
    assert!(
        evaluation
            .arms
            .iter()
            .all(|row| row.tool_call_count <= evaluation.tool_call_budget)
    );
    let over = control(&campaign, "integrated-over-tool-budget")?;
    assert_eq!(
        over.denial.as_deref(),
        Some("Withheld(UnmatchedBudget(IntegratedMemory))")
    );
    Ok(())
}

// The incomplete-path control reports the memory I/O its own partial run observed.
#[test]
fn incomplete_path_control_reports_its_observed_memory_io() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    let mut root = neural_stream_memory_ir_shell::pilot::compose(
        &neural_stream_memory_ir_shell::pilot::declaration(),
    )?;
    let _partial = neural_stream_memory_ir_shell::pilot::run_until(
        &mut root,
        neural_stream_memory_ir_shell::pilot::Control::None,
        neural_stream_memory_ir_core::pilot::Stage::Image,
    )?;
    let stopped = control(&campaign, "path-stops-after-image")?;
    assert_eq!(stopped.memory_io_count, root.memory_io_count());
    assert_eq!(stopped.memory_io_count, 5);
    let over = control(&campaign, "integrated-over-tool-budget")?;
    assert_eq!(over.memory_io_count, 0);
    Ok(())
}

// The receipt makes no universal-benefit, safe-forgetting, or unbounded-improvement claim.
#[test]
fn receipt_keeps_explicit_non_claims_false() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::pilot::evaluate()?;
    let expected_not_claimed = false;

    assert_eq!(
        campaign.receipt.is_universal_benefit_claimed,
        expected_not_claimed
    );
    assert_eq!(
        campaign.receipt.is_safe_forgetting_claimed,
        expected_not_claimed
    );
    assert_eq!(
        campaign.receipt.is_unbounded_improvement_claimed,
        expected_not_claimed
    );
    Ok(())
}
