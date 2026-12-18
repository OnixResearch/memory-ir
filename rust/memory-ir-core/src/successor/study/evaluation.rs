/// Execute the bounded pure compiler for each task, without hidden oracle values.
// r[impl memory_compiler_successor.replay]
pub fn replay(
    program: super::Program,
    inputs: &[super::Input],
    contract: super::Contract,
) -> Result<super::Observation, crate::successor::Error> {
    validate_contract(contract)?;
    super::admit_program(program)?;
    if inputs.is_empty() || inputs.len() > super::MAX_TASKS {
        return Err(crate::successor::Error::InvalidCount);
    }
    let mut work = super::Work::default();
    let mut outputs = alloc::vec::Vec::with_capacity(inputs.len());
    for input in inputs {
        if u64::from(work.calls) >= contract.call_limit_count.items() {
            return Err(crate::successor::Error::BudgetExceeded);
        }
        let output = super::compile(program, input)?;
        work.calls = work.calls.saturating_add(1);
        work.examinations = work.examinations.saturating_add(output.examinations);
        if u64::from(work.examinations) > contract.examination_limit_count.items() {
            return Err(crate::successor::Error::BudgetExceeded);
        }
        outputs.push(output);
    }
    debug_assert_eq!(outputs.len(), inputs.len());
    debug_assert!(u64::from(work.examinations) <= contract.examination_limit_count.items());
    Ok(super::Observation {
        contract,
        program,
        outputs,
        work,
    })
}

/// Deterministically verify an observed replay. Verification work is a separate run.
pub fn assess(
    observed: &super::Observation,
    program: super::Program,
    inputs: &[super::Input],
    contract: super::Contract,
) -> Result<(), crate::successor::Error> {
    let expected = replay(program, inputs, contract)?;
    if observed != &expected {
        return Err(crate::successor::Error::ReplayMismatch);
    }
    Ok(())
}

/// Refuse mismatched budgets and environments before publishing paired scores.
pub fn compare(
    parent: &super::Observation,
    candidate: &super::Observation,
) -> Result<(), crate::successor::Error> {
    validate_contract(parent.contract)?;
    if parent.contract != candidate.contract || parent.outputs.len() != candidate.outputs.len() {
        return Err(crate::successor::Error::ReplayMismatch);
    }
    complete(parent)?;
    complete(candidate)?;
    Ok(())
}

/// Validate counts and ceilings without treating a prescreen as a complete gate.
pub fn complete(observed: &super::Observation) -> Result<(), crate::successor::Error> {
    validate_contract(observed.contract)?;
    super::admit_program(observed.program)?;
    if observed.outputs.is_empty() || observed.outputs.len() > super::MAX_TASKS {
        return Err(crate::successor::Error::InvalidCount);
    }
    let mut examinations = 0_u32;
    for output in &observed.outputs {
        if output.answer != output.memory.map(|value| value % 7) {
            return Err(crate::successor::Error::ReplayMismatch);
        }
        if output.examinations == 0 || output.examinations > 8 {
            return Err(crate::successor::Error::ReplayMismatch);
        }
        examinations = examinations.saturating_add(output.examinations);
    }
    let calls =
        u32::try_from(observed.outputs.len()).map_err(|_| crate::successor::Error::InvalidCount)?;
    let expected = super::Work {
        calls,
        examinations,
        model_calls: 0,
        tool_calls: 0,
    };
    if observed.work != expected {
        return Err(crate::successor::Error::ReplayMismatch);
    }
    if u64::from(calls) > observed.contract.call_limit_count.items()
        || u64::from(examinations) > observed.contract.examination_limit_count.items()
    {
        return Err(crate::successor::Error::BudgetExceeded);
    }
    debug_assert_eq!(observed.work.calls, calls);
    debug_assert_eq!(observed.work.examinations, examinations);
    Ok(())
}

/// Score actual outputs using oracle values available only to the evaluator.
pub fn score(
    observed: &super::Observation,
    oracle: &[Option<u16>],
) -> Result<super::Score, crate::successor::Error> {
    complete(observed)?;
    if observed.outputs.len() != oracle.len() {
        return Err(crate::successor::Error::ReplayMismatch);
    }
    let mut result = super::Score::default();
    for (output, expected) in observed.outputs.iter().zip(oracle) {
        result.tasks = result.tasks.saturating_add(1);
        result.memory_correct = result
            .memory_correct
            .saturating_add(u32::from(output.memory == *expected));
        result.answer_correct = result
            .answer_correct
            .saturating_add(u32::from(output.answer == expected.map(|value| value % 7)));
    }
    debug_assert!(result.memory_correct <= result.tasks);
    debug_assert!(result.answer_correct <= result.tasks);
    Ok(result)
}

fn validate_contract(contract: super::Contract) -> Result<(), crate::successor::Error> {
    for identity in [
        contract.experiment,
        contract.evidence,
        contract.tasks,
        contract.tools,
        contract.mocks,
    ] {
        crate::successor::validation::required(identity)?;
    }
    for root in crate::successor::TrustRoot::ALL {
        crate::successor::validation::required(contract.roots.identity(root))?;
    }
    if contract.call_limit_count.items() == 0 || contract.call_limit_count.items() > 32 {
        return Err(crate::successor::Error::BudgetExceeded);
    }
    if contract.examination_limit_count.items() == 0
        || contract.examination_limit_count.items() > 128
    {
        return Err(crate::successor::Error::BudgetExceeded);
    }
    debug_assert!(contract.call_limit_count.items() <= 32);
    debug_assert!(contract.examination_limit_count.items() <= 128);
    Ok(())
}
