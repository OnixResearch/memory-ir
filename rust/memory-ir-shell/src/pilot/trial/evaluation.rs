//! Evaluation controls: unmatched budget, opened final family, incomplete path.

type Verdict = neural_stream_memory_ir_core::pilot::Verdict;
type Block = neural_stream_memory_ir_core::pilot::VerdictBlock;

/// One evaluation control row. `memory_io_count` is the memory I/O the
/// control's own run observed: zero for a selection-only control, which runs
/// no path.
fn control(
    id: &'static str,
    verdicts: [Verdict; 2],
    completion: String,
    memory_io_count: u32,
) -> super::ControlRow {
    let [observed, expected] = verdicts;
    let is_passed = observed == expected;
    super::ControlRow {
        id,
        expected_stage: "Evaluation".to_string(),
        denied_stage: is_passed.then(|| "Evaluation".to_string()),
        denial: Some(format!("{observed:?}")),
        completion,
        fallback_claim: "NotApplicable".to_string(),
        dependent_effect_count: Some(0),
        network_count: 0,
        trainer_start_count: 0,
        memory_io_count,
        passed: is_passed,
    }
}

/// Run the three evaluation controls against the observed arm rows.
///
/// # Errors
///
/// Returns a composition or fixture failure from the incomplete-path run.
pub(super) fn controls(
    prereg: neural_stream_memory_ir_core::pilot::Preregistration,
    rows: [neural_stream_memory_ir_core::pilot::ArmRow; 4],
    run: &super::super::stages::Run,
) -> Result<Vec<super::ControlRow>, super::super::Error> {
    let mut over = rows;
    over[3].tool_call_count = prereg.tool_call_count.saturating_add(1);
    let opened = neural_stream_memory_ir_core::pilot::Preregistration {
        is_final_unopened: false,
        ..prereg
    };
    let mut root = super::super::compose(&super::super::declaration())?;
    let partial = super::super::run_until(
        &mut root,
        super::super::stages::Control::None,
        neural_stream_memory_ir_core::pilot::Stage::Image,
    )?;
    let complete = format!("{:?}", run.chain().completion());
    let checks = vec![
        control(
            "integrated-over-tool-budget",
            [
                neural_stream_memory_ir_core::pilot::select(&prereg, &over, run.chain()).verdict,
                Verdict::Withheld(Block::UnmatchedBudget(
                    neural_stream_memory_ir_core::pilot::Arm::IntegratedMemory,
                )),
            ],
            complete.clone(),
            0,
        ),
        control(
            "hidden-final-family-access",
            [
                neural_stream_memory_ir_core::pilot::select(&opened, &rows, run.chain()).verdict,
                Verdict::Withheld(Block::FamiliesInvalid),
            ],
            complete,
            0,
        ),
        control(
            "path-stops-after-image",
            [
                neural_stream_memory_ir_core::pilot::select(&prereg, &rows, partial.chain())
                    .verdict,
                Verdict::Withheld(Block::IntegratedPathIncomplete),
            ],
            format!("{:?}", partial.chain().completion()),
            root.memory_io_count(),
        ),
    ];
    debug_assert_eq!(checks.len(), 3);
    debug_assert_eq!(
        root.host
            .effects_after(neural_stream_memory_ir_core::pilot::Stage::Image),
        0
    );
    Ok(checks)
}
