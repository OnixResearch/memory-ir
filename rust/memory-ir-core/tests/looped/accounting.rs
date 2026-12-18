type Evidence = neural_stream_memory_ir_core::looped::ExitEvidence;

#[test]
fn post_hoc_selection_claims_no_saved_work() -> Result<(), crate::support::Error> {
    let account = neural_stream_memory_ir_core::looped::account_work(
        &crate::support::trace(4, Evidence::PostHocSelection),
        24,
    )?;
    assert_eq!(account.executed_steps, 4);
    assert_eq!(account.selected_step, 2);
    assert_eq!(account.block_applications_per_token, 96);
    assert!(!account.is_early_termination);
    assert_eq!(account.saved_steps, 0);
    Ok(())
}

#[test]
fn post_hoc_selection_cannot_report_fewer_executed_steps() {
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(
            &crate::support::trace(2, Evidence::PostHocSelection),
            24,
        ),
        Err(crate::support::Error::TraceInconsistent)
    );
}

#[test]
fn observed_runtime_stop_reports_executed_depth() -> Result<(), crate::support::Error> {
    let account = neural_stream_memory_ir_core::looped::account_work(
        &crate::support::trace(2, Evidence::RuntimeStopped),
        48,
    )?;
    assert_eq!(account.executed_steps, 2);
    assert_eq!(account.block_applications_per_token, 96);
    assert!(account.is_early_termination);
    assert_eq!(account.saved_steps, 2);
    Ok(())
}

#[test]
fn fixed_depth_completion_requires_full_depth() -> Result<(), crate::support::Error> {
    let mut trace = crate::support::trace(2, Evidence::RuntimeStopped);
    trace.invocation.exit = neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth;
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&trace, 24),
        Err(crate::support::Error::TraceInconsistent)
    );
    trace.termination = neural_stream_memory_ir_core::looped::Termination::Timeout;
    let account = neural_stream_memory_ir_core::looped::account_work(&trace, 24)?;
    assert!(!account.is_early_termination);
    assert_eq!(account.saved_steps, 0);
    Ok(())
}

#[test]
fn malformed_step_observations_are_rejected() {
    let mut deep = crate::support::trace(4, Evidence::PostHocSelection);
    deep.invocation.requested_steps = 5;
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&deep, 24),
        Err(crate::support::Error::DepthOutOfRange)
    );
    let mut selected = crate::support::trace(4, Evidence::PostHocSelection);
    selected.selected_step = 5;
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&selected, 24),
        Err(crate::support::Error::StepCountInvalid)
    );
    let mut overexecuted = crate::support::trace(4, Evidence::PostHocSelection);
    overexecuted.executed_steps = 5;
    overexecuted
        .decode
        .push(neural_stream_memory_ir_core::looped::DecodeStatus::Typed);
    overexecuted.gates_ppm.push(600_000);
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&overexecuted, 24),
        Err(crate::support::Error::StepCountInvalid)
    );
    let mut decode = crate::support::trace(4, Evidence::PostHocSelection);
    decode.decode.pop();
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&decode, 24),
        Err(crate::support::Error::StepObservationMismatch)
    );
    let mut gates = crate::support::trace(4, Evidence::PostHocSelection);
    gates.gates_ppm[0] = 1_000_001;
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&gates, 24),
        Err(crate::support::Error::StepObservationMismatch)
    );
    let mut ungated = crate::support::trace(4, Evidence::PostHocSelection);
    ungated.gates_ppm.clear();
    assert!(neural_stream_memory_ir_core::looped::account_work(&ungated, 24).is_ok());
}

// Gate observations are per executed step: a count that disagrees with the
// executed depth is a malformed trace, not an account.
#[test]
fn gate_observations_must_match_the_executed_depth() {
    let mut extra = crate::support::trace(2, Evidence::RuntimeStopped);
    extra.gates_ppm.push(600_000);
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&extra, 24),
        Err(crate::support::Error::StepObservationMismatch)
    );
    let mut short = crate::support::trace(4, Evidence::PostHocSelection);
    short.gates_ppm.pop();
    assert_eq!(
        neural_stream_memory_ir_core::looped::account_work(&short, 24),
        Err(crate::support::Error::StepObservationMismatch)
    );
}

// A trace that requests zero steps names no trained depth, and one beyond
// TRAINED_DEPTH is not trained either.
#[test]
fn requested_depth_outside_the_trained_range_is_refused() {
    use neural_stream_memory_ir_core::looped::{account_work, Error};

    let mut zero = crate::support::trace(1, Evidence::PostHocSelection);
    zero.invocation.requested_steps = 0;
    assert_eq!(account_work(&zero, 24), Err(Error::DepthOutOfRange));

    let mut beyond = crate::support::trace(1, Evidence::PostHocSelection);
    beyond.invocation.requested_steps = neural_stream_memory_ir_core::looped::TRAINED_DEPTH + 1;
    assert_eq!(account_work(&beyond, 24), Err(Error::DepthOutOfRange));
}

// A gate probability of exactly one million ppm is valid, while one above it is not.
#[test]
fn maximum_gate_probability_is_inclusive() {
    use neural_stream_memory_ir_core::looped::{account_work, Error};

    let mut maximum = crate::support::trace(4, Evidence::PostHocSelection);
    maximum.gates_ppm[0] = 1_000_000;
    assert!(account_work(&maximum, 24).is_ok());
    maximum.gates_ppm[0] = 1_000_001;
    assert_eq!(
        account_work(&maximum, 24),
        Err(Error::StepObservationMismatch)
    );
}

// A learned exit threshold shares the gates' parts-per-million range: one above
// one million names an exit no gate can reach, with or without gate values,
// whether the run stopped early or not; one million itself stays valid.
#[test]
fn a_learned_threshold_above_one_million_ppm_is_refused() {
    use neural_stream_memory_ir_core::looped::{account_work, Error, ExitPolicy};

    for threshold_ppm in [1_000_001, u32::MAX] {
        for (executed_steps, evidence) in [
            (4, Evidence::PostHocSelection),
            (2, Evidence::RuntimeStopped),
        ] {
            let mut trace = crate::support::trace(executed_steps, evidence);
            trace.invocation.exit = ExitPolicy::LearnedThreshold(threshold_ppm);
            assert_eq!(
                account_work(&trace, 24),
                Err(Error::StepObservationMismatch)
            );
            trace.gates_ppm.clear();
            assert_eq!(
                account_work(&trace, 24),
                Err(Error::StepObservationMismatch)
            );
            trace.invocation.exit = ExitPolicy::LearnedThreshold(1_000_000);
            assert!(account_work(&trace, 24).is_ok());
        }
    }
}

// A model with no decoder layers would account its executed steps as no work:
// zero layers is refused for a run stopped early and for a full fixed-depth
// run alike, beside the requested-depth check and so before the trace is
// read; one layer charges one block application per executed step.
#[test]
fn a_model_without_layers_accounts_no_work() -> Result<(), crate::support::Error> {
    use neural_stream_memory_ir_core::looped::{account_work, Error, ExitPolicy};

    let stopped = crate::support::trace(2, Evidence::RuntimeStopped);
    let mut fixed = crate::support::trace(4, Evidence::PostHocSelection);
    fixed.invocation.exit = ExitPolicy::FixedDepth;
    for (trace, executed_steps) in [(stopped, 2), (fixed, 4)] {
        assert_eq!(account_work(&trace, 0), Err(Error::DepthOutOfRange));
        let account = account_work(&trace, 1)?;
        assert_eq!(account.executed_steps, executed_steps);
        assert_eq!(
            account.block_applications_per_token,
            u32::from(executed_steps)
        );
    }
    let mut malformed = crate::support::trace(4, Evidence::PostHocSelection);
    malformed.decode.pop();
    assert_eq!(account_work(&malformed, 0), Err(Error::DepthOutOfRange));
    assert_eq!(
        account_work(&malformed, 1),
        Err(Error::StepObservationMismatch)
    );
    Ok(())
}
