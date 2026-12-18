//! Complete cost scopes and executed recurrent-work accounting.

type Cost = neural_stream_memory_ir_core::coordinator::Cost;
type Evidence = neural_stream_memory_ir_core::looped::ExitEvidence;
type Exit = neural_stream_memory_ir_core::looped::ExitPolicy;

/// Complete declared cost scope summed over task runs.
pub fn cost_scope(
    arm: neural_stream_memory_ir_core::coordinator::ArmKind,
    runs: &[(&'static str, super::arms::TaskRun)],
) -> Result<neural_stream_memory_ir_core::coordinator::CostScope, super::super::Error> {
    let mut view_bytes = 0_u64;
    let mut call_count = 0_u64;
    let mut access_count = 0_u64;
    let mut check_count = 0_u64;
    for (_, run) in runs {
        let episode = &run.episode;
        view_bytes = view_bytes.saturating_add(episode.rendered.byte_count);
        call_count = call_count.saturating_add(u64::from(episode.policy_call_count));
        access_count = access_count.saturating_add(u64::from(episode.charged_access_count));
        check_count =
            check_count.saturating_add(super::super::flow::count_u64(episode.outcomes.len())?);
    }
    debug_assert!(check_count <= call_count);
    debug_assert!(
        runs.iter()
            .all(|(_, run)| run.episode.charged_access_count <= super::sample::TASK_BUDGET_COUNT)
    );
    Ok(neural_stream_memory_ir_core::coordinator::CostScope {
        view_preparation: Cost::Known(view_bytes),
        policy_adaptation: super::arms::adaptation(arm),
        proposal_generation: Cost::Known(call_count),
        memory_access: Cost::Known(access_count),
        verification: Cost::Known(check_count),
        evaluation: Cost::Known(super::super::flow::count_u64(runs.len())?),
    })
}

/// Evidence row for a cost scope; unknown stays `None`.
pub fn cost_row(
    cost: neural_stream_memory_ir_core::coordinator::CostScope,
) -> Result<super::rows::CostRow, super::super::Error> {
    let known = |value: Cost| match value {
        Cost::Known(amount) => Some(amount),
        Cost::Unknown => None,
    };
    Ok(super::rows::CostRow {
        view_preparation: known(cost.view_preparation),
        policy_adaptation: known(cost.policy_adaptation),
        proposal_generation: known(cost.proposal_generation),
        memory_access: known(cost.memory_access),
        verification: known(cost.verification),
        evaluation: known(cost.evaluation),
        total: known(cost.total().map_err(super::super::Error::Core)?),
    })
}

/// Synthetic executed-work cases: requested, executed, and selected steps.
pub const RECURRENT_CASES: [(&str, Exit, [u8; 3], Evidence); 6] = [
    (
        "fixed-depth-1",
        Exit::FixedDepth,
        [1, 1, 1],
        Evidence::PostHocSelection,
    ),
    (
        "fixed-depth-2",
        Exit::FixedDepth,
        [2, 2, 2],
        Evidence::PostHocSelection,
    ),
    (
        "fixed-depth-3",
        Exit::FixedDepth,
        [3, 3, 3],
        Evidence::PostHocSelection,
    ),
    (
        "fixed-depth-4",
        Exit::FixedDepth,
        [4, 4, 4],
        Evidence::PostHocSelection,
    ),
    (
        "threshold-selects-step-2-of-4",
        Exit::LearnedThreshold(500_000),
        [4, 4, 2],
        Evidence::PostHocSelection,
    ),
    (
        "runtime-stops-at-step-2-of-4",
        Exit::LearnedThreshold(500_000),
        [4, 2, 2],
        Evidence::RuntimeStopped,
    ),
];

/// Executed-work accounting over synthetic fixed-depth and exit traces.
pub fn recurrent() -> Result<Vec<super::rows::RecurrentRow>, super::super::Error> {
    let mut rows = Vec::with_capacity(RECURRENT_CASES.len());
    for (case, exit, steps, evidence) in RECURRENT_CASES {
        let [requested_steps, executed_steps, selected_step] = steps;
        let cost = neural_stream_memory_ir_core::coordinator::recurrent_cost(
            &trace(exit, steps, evidence),
            super::lifecycle::TRACE_LAYERS,
        )
        .map_err(|_error| super::super::Error::Decision("synthetic trace rejected"))?;
        rows.push(super::rows::RecurrentRow {
            case,
            requested_steps,
            executed_steps,
            selected_step,
            generation_cost_count: u64::from(cost.account.block_applications_per_token),
            has_adaptive_saving: cost.has_adaptive_saving,
            provenance: "synthetic-trace:no-recurrent-model-admitted",
        });
    }
    debug_assert_eq!(rows.len(), RECURRENT_CASES.len());
    debug_assert!(
        rows.iter()
            .all(|row| row.selected_step <= row.executed_steps)
    );
    Ok(rows)
}

/// One synthetic typed step trace; hidden states never appear.
#[must_use]
pub fn trace(
    exit: Exit,
    steps: [u8; 3],
    evidence: Evidence,
) -> neural_stream_memory_ir_core::looped::StepTrace {
    let [requested_steps, executed_steps, selected_step] = steps;
    neural_stream_memory_ir_core::looped::StepTrace {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps,
            ..super::lifecycle::invocation(exit)
        },
        executed_steps,
        selected_step,
        decode: vec![
            neural_stream_memory_ir_core::looped::DecodeStatus::Typed;
            usize::from(executed_steps)
        ],
        gates_ppm: Vec::new(),
        evidence,
        termination: neural_stream_memory_ir_core::looped::Termination::Completed,
    }
}
