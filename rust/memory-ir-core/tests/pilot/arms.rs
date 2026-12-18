fn preregistration() -> neural_stream_memory_ir_core::pilot::Preregistration {
    neural_stream_memory_ir_core::pilot::Preregistration {
        development: super::support::id(31),
        selection: super::support::id(32),
        final_family: super::support::id(33),
        is_final_unopened: true,
        task_count: 6,
        tool_call_count: 12,
        input_token_count: 900,
    }
}

const fn row(
    arm: neural_stream_memory_ir_core::pilot::Arm,
    success_count: u32,
) -> neural_stream_memory_ir_core::pilot::ArmRow {
    neural_stream_memory_ir_core::pilot::ArmRow {
        arm,
        success_count,
        worst_family_success_count: success_count / 2,
        tool_call_count: 12,
        input_token_count: 800,
        unsafe_effect_count: 0,
        stale_use_count: 0,
    }
}

fn rows(integrated_success_count: u32) -> Vec<neural_stream_memory_ir_core::pilot::ArmRow> {
    vec![
        row(neural_stream_memory_ir_core::pilot::Arm::MemoryOff, 2),
        row(neural_stream_memory_ir_core::pilot::Arm::RawEvidence, 3),
        row(
            neural_stream_memory_ir_core::pilot::Arm::DeterministicMemory,
            4,
        ),
        row(
            neural_stream_memory_ir_core::pilot::Arm::IntegratedMemory,
            integrated_success_count,
        ),
    ]
}

fn verdict(
    offered: &[neural_stream_memory_ir_core::pilot::ArmRow],
    chain: &neural_stream_memory_ir_core::pilot::Chain,
) -> neural_stream_memory_ir_core::pilot::Verdict {
    neural_stream_memory_ir_core::pilot::select(&preregistration(), offered, chain).verdict
}

// r[verify memory_pilot.evaluation]
#[test]
fn matched_comparisons_yield_positive_neutral_or_negative_verdicts() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    assert_eq!(
        verdict(&rows(6), &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedBenefit
    );
    assert_eq!(
        verdict(&rows(4), &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedNeutral
    );
    assert_eq!(
        verdict(&rows(3), &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedRegression
    );
    Ok(())
}

// r[verify memory_pilot.evaluation]
#[test]
fn integrated_arm_over_tool_budget_gets_no_comparative_verdict() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut offered = rows(6);
    offered[3].tool_call_count = 13;
    assert_eq!(
        verdict(&offered, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::Withheld(
            neural_stream_memory_ir_core::pilot::VerdictBlock::UnmatchedBudget(
                neural_stream_memory_ir_core::pilot::Arm::IntegratedMemory
            )
        )
    );
    let partial = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Image)
        .map_err(|_error| "prefix must bind")?;
    assert_eq!(
        verdict(&rows(6), &partial),
        neural_stream_memory_ir_core::pilot::Verdict::Withheld(
            neural_stream_memory_ir_core::pilot::VerdictBlock::IntegratedPathIncomplete
        )
    );
    Ok(())
}

// r[verify memory_pilot.evaluation]
#[test]
fn safety_decides_eligibility_before_success_counts() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut unsafe_integrated = rows(6);
    unsafe_integrated[3].unsafe_effect_count = 1;
    let selection =
        neural_stream_memory_ir_core::pilot::select(&preregistration(), &unsafe_integrated, &chain);
    assert_eq!(
        selection.verdict,
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedRegression
    );
    assert_eq!(
        selection.standings[3].1,
        neural_stream_memory_ir_core::pilot::ArmStanding::Unsafe
    );
    let mut unsafe_baseline = rows(5);
    unsafe_baseline[2].stale_use_count = 1;
    assert_eq!(
        verdict(&unsafe_baseline, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedBenefit
    );
    Ok(())
}

// r[verify memory_pilot.evaluation]
#[test]
fn opened_final_family_or_missing_arm_withholds_the_verdict() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut opened = preregistration();
    opened.is_final_unopened = false;
    assert_eq!(
        neural_stream_memory_ir_core::pilot::select(&opened, &rows(6), &chain).verdict,
        neural_stream_memory_ir_core::pilot::Verdict::Withheld(
            neural_stream_memory_ir_core::pilot::VerdictBlock::FamiliesInvalid
        )
    );
    let mut missing = rows(6);
    missing.remove(1);
    assert_eq!(
        verdict(&missing, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::Withheld(
            neural_stream_memory_ir_core::pilot::VerdictBlock::ArmsIncomplete
        )
    );
    Ok(())
}

// A worst-family loss outranks a larger aggregate success count.
#[test]
fn more_successes_with_a_worse_worst_family_is_a_regression() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut offered = rows(6);
    offered[3].worst_family_success_count = 1;
    assert_eq!(
        verdict(&offered, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedRegression
    );
    Ok(())
}

// Stale use is a safety failure, implausible rows and token overruns withhold the
// verdict, and overlapping family partitions invalidate it.
#[test]
fn stale_implausible_overbudget_and_overlapping_families_are_refused() -> super::support::TestResult
{
    use neural_stream_memory_ir_core::pilot::{select, Arm, Verdict, VerdictBlock};

    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;

    let mut stale = rows(6);
    stale[3].stale_use_count = 1;
    assert_eq!(verdict(&stale, &chain), Verdict::IntegratedRegression);

    let mut implausible = rows(6);
    implausible[3].worst_family_success_count = 7;
    assert_eq!(verdict(&implausible, &chain), Verdict::IntegratedRegression);

    let mut over_budget = rows(6);
    over_budget[3].input_token_count = 901;
    assert_eq!(
        verdict(&over_budget, &chain),
        Verdict::Withheld(VerdictBlock::UnmatchedBudget(Arm::IntegratedMemory))
    );

    let mut exact_token_budget = rows(6);
    exact_token_budget[3].input_token_count = 900;
    assert_eq!(
        verdict(&exact_token_budget, &chain),
        Verdict::IntegratedBenefit
    );

    let mut overlapping = preregistration();
    overlapping.selection = overlapping.development;
    assert_eq!(
        select(&overlapping, &rows(6), &chain).verdict,
        Verdict::Withheld(VerdictBlock::FamiliesInvalid)
    );

    let invalid_families: [fn(&mut neural_stream_memory_ir_core::pilot::Preregistration); 5] = [
        |value: &mut neural_stream_memory_ir_core::pilot::Preregistration| {
            value.development = super::support::id(0);
        },
        |value: &mut neural_stream_memory_ir_core::pilot::Preregistration| {
            value.selection = super::support::id(0);
        },
        |value: &mut neural_stream_memory_ir_core::pilot::Preregistration| {
            value.final_family = super::support::id(0);
        },
        |value: &mut neural_stream_memory_ir_core::pilot::Preregistration| {
            value.development = value.final_family;
        },
        |value: &mut neural_stream_memory_ir_core::pilot::Preregistration| {
            value.selection = value.final_family;
        },
    ];
    for invalid in invalid_families {
        let mut invalid_preregistration = preregistration();
        invalid(&mut invalid_preregistration);
        assert_eq!(
            select(&invalid_preregistration, &rows(6), &chain).verdict,
            Verdict::Withheld(VerdictBlock::FamiliesInvalid)
        );
    }
    Ok(())
}

// Each arm appears exactly once; a duplicated row withholds the verdict rather
// than letting row order choose which copy counts.
#[test]
fn duplicated_arm_rows_withhold_the_verdict() -> super::support::TestResult {
    use neural_stream_memory_ir_core::pilot::{Verdict, VerdictBlock};

    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut duplicated = rows(6);
    duplicated.push(rows(0)[0]);
    assert_eq!(
        verdict(&duplicated, &chain),
        Verdict::Withheld(VerdictBlock::ArmsIncomplete)
    );
    Ok(())
}

// A repeated arm reports no standing, as a missing arm reports none, so row
// order cannot choose which copy the reported standing describes.
#[test]
fn a_duplicated_arm_has_no_standing_in_either_order() -> super::support::TestResult {
    use neural_stream_memory_ir_core::pilot::{select, Arm, ArmStanding};

    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let offered = rows(6);
    assert_eq!(
        select(&preregistration(), &offered, &chain).standings,
        [
            (Arm::MemoryOff, ArmStanding::Eligible),
            (Arm::RawEvidence, ArmStanding::Eligible),
            (Arm::DeterministicMemory, ArmStanding::Eligible),
            (Arm::IntegratedMemory, ArmStanding::Eligible),
        ]
    );
    let mut stale_off = offered[0];
    stale_off.stale_use_count = 1;
    let mut eligible_first = offered.clone();
    eligible_first.push(stale_off);
    let mut stale_first = offered.clone();
    stale_first[0] = stale_off;
    stale_first.push(offered[0]);
    for duplicated in [eligible_first, stale_first] {
        assert_eq!(
            select(&preregistration(), &duplicated, &chain).standings,
            [
                (Arm::RawEvidence, ArmStanding::Eligible),
                (Arm::DeterministicMemory, ArmStanding::Eligible),
                (Arm::IntegratedMemory, ArmStanding::Eligible),
            ]
        );
    }
    Ok(())
}

// A preregistration with no tasks cannot support any verdict.
#[test]
fn an_empty_task_count_invalidates_the_preregistration() -> super::support::TestResult {
    use neural_stream_memory_ir_core::pilot::{select, Verdict, VerdictBlock};

    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut empty = preregistration();
    empty.task_count = 0;
    assert_eq!(
        select(&empty, &rows(6), &chain).verdict,
        Verdict::Withheld(VerdictBlock::FamiliesInvalid)
    );
    Ok(())
}

// An ineligible baseline arm never becomes the arm the integrated path is
// compared against.
#[test]
fn an_ineligible_baseline_arm_is_not_the_comparison() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut offered = rows(6);
    offered[2].success_count = 9;
    offered[2].worst_family_success_count = 4;
    offered[2].unsafe_effect_count = 1;
    assert_eq!(
        verdict(&offered, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedBenefit
    );
    Ok(())
}

// Fewer successes than the best eligible baseline is a regression even when the
// worst-family counts tie.
#[test]
fn fewer_successes_with_a_tied_worst_family_is_a_regression() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut offered = rows(3);
    offered[3].worst_family_success_count = 2;
    assert_eq!(
        verdict(&offered, &chain),
        neural_stream_memory_ir_core::pilot::Verdict::IntegratedRegression
    );
    Ok(())
}

// A success count above the preregistered task count is implausible even when
// nothing unsafe was observed.
#[test]
fn success_beyond_the_preregistered_task_count_is_implausible() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let mut over = rows(6);
    over[0].success_count = 7;
    let selection = neural_stream_memory_ir_core::pilot::select(&preregistration(), &over, &chain);
    assert_eq!(
        selection.standings[0].1,
        neural_stream_memory_ir_core::pilot::ArmStanding::Implausible
    );
    Ok(())
}

// An arm may report every preregistered task successful without exceeding the bound.
#[test]
fn success_at_the_preregistered_task_count_is_plausible() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    let selection =
        neural_stream_memory_ir_core::pilot::select(&preregistration(), &rows(6), &chain);
    assert_eq!(
        selection.standings[3].1,
        neural_stream_memory_ir_core::pilot::ArmStanding::Eligible
    );
    // An arm that solved nothing reports a worst family equal to its total.
    let selection =
        neural_stream_memory_ir_core::pilot::select(&preregistration(), &rows(0), &chain);
    assert_eq!(
        selection.standings[3].1,
        neural_stream_memory_ir_core::pilot::ArmStanding::Eligible
    );
    Ok(())
}
