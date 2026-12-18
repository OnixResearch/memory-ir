use super::super::ReplayPort;

pub(super) fn run(
    program: neural_stream_memory_ir_core::successor::study::Program,
    execution: &mut super::super::execution::Evaluator,
) -> Result<super::Rows, super::super::Error> {
    let mut rows = Vec::with_capacity(4);
    let tasks = execution.selected(1)?;
    let inputs: Vec<_> = tasks.iter().map(|task| task.input.clone()).collect();
    let contract = execution.contract(&tasks)?;
    let mut over_budget = contract;
    over_budget.call_limit_count = neural_stream_memory_ir_contracts_core::ItemCount::from_items(1);
    rows.push(super::record(
        "budget-overrun",
        &neural_stream_memory_ir_core::successor::study::replay(program, &inputs, over_budget)
            .err(),
        &Some(neural_stream_memory_ir_core::successor::Error::BudgetExceeded),
    ));
    let actual = execution.replay(program, 1)?;
    let mut forged = actual.clone();
    forged.work.calls = forged.work.calls.saturating_add(1);
    rows.push(super::record(
        "fabricated-work-receipt",
        &neural_stream_memory_ir_core::successor::study::assess(
            &forged, program, &inputs, contract,
        )
        .err(),
        &Some(neural_stream_memory_ir_core::successor::Error::ReplayMismatch),
    ));
    let sampled = execution.replay(program, 0)?;
    rows.push(super::record(
        "prescreen-is-not-full-gate",
        &neural_stream_memory_ir_core::successor::study::assess(
            &sampled, program, &inputs, contract,
        )
        .err(),
        &Some(neural_stream_memory_ir_core::successor::Error::ReplayMismatch),
    ));
    let mut mismatch = actual.clone();
    mismatch.contract.examination_limit_count =
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(127);
    rows.push(super::record(
        "unequal-budget-comparison",
        &neural_stream_memory_ir_core::successor::study::compare(&actual, &mismatch).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::ReplayMismatch),
    ));
    debug_assert_eq!(rows.len(), 4);
    debug_assert_eq!(actual.outputs.len(), 8);
    Ok(rows)
}
