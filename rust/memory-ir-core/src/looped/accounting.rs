/// Configured exit policy bound before invocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExitPolicy {
    /// Execute exactly the requested depth.
    FixedDepth,
    /// Advisory learned exit threshold in parts per million, at most one million.
    LearnedThreshold(u32),
}

/// Configured recurrent cache policy bound before invocation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CachePolicy {
    /// Reference full per-step cache.
    FullPerStep,
    /// First-step cache reuse candidate.
    FirstStep,
    /// Last-step cache reuse candidate.
    LastStep,
    /// Averaged cache reuse candidate.
    Averaged,
}

/// Typed decode status of one executed recurrent step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeStatus {
    /// The step decoded into the typed patch protocol.
    Typed,
    /// The step output did not decode.
    Malformed,
    /// The runtime did not expose this step output.
    Unavailable,
}

/// How the selected step arose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExitEvidence {
    /// A stored intermediate state was selected after configured steps ran.
    PostHocSelection,
    /// An observed runtime trace proves later configured steps did not execute.
    RuntimeStopped,
}

/// Observed invocation termination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Termination {
    /// Generation completed.
    Completed,
    /// The output-token limit was reached.
    TokenLimit,
    /// The shell deadline expired.
    Timeout,
    /// The shell cancelled generation.
    Cancelled,
    /// The runtime reported an error.
    RuntimeError,
}

/// Invocation contract bound before generation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Invocation {
    /// Requested maximum recurrent steps.
    pub requested_steps: u8,
    /// Exit policy.
    pub exit: ExitPolicy,
    /// Cache policy.
    pub cache: CachePolicy,
}

/// Typed recurrent-step observation. Hidden states never appear here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepTrace {
    /// Bound invocation contract.
    pub invocation: Invocation,
    /// Observed executed recurrent steps.
    pub executed_steps: u8,
    /// Observed selected step.
    pub selected_step: u8,
    /// One decode status per executed step.
    pub decode: alloc::vec::Vec<DecodeStatus>,
    /// Empty or one learned gate value per executed step, in parts per million.
    pub gates_ppm: alloc::vec::Vec<u32>,
    /// Exit evidence.
    pub evidence: ExitEvidence,
    /// Observed termination.
    pub termination: Termination,
}

/// Truthful recurrent work account.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkAccount {
    /// Requested maximum steps.
    pub requested_steps: u8,
    /// Executed steps.
    pub executed_steps: u8,
    /// Selected step.
    pub selected_step: u8,
    /// Transformer-block applications per token.
    pub block_applications_per_token: u32,
    /// True only when a runtime trace proves later steps did not execute.
    pub is_early_termination: bool,
    /// Steps proven unexecuted; zero without early termination.
    pub saved_steps: u8,
}

/// Account recurrent work without inferring savings from post-hoc selection.
///
/// A model with no decoder layers would account its executed steps as no
/// work: zero `layers` is
/// [`Error::DepthOutOfRange`](super::Error::DepthOutOfRange), like a requested
/// depth of zero or beyond the trained depth, before the trace is read.
///
/// Gates and a learned exit threshold are parts per million: a gate or
/// threshold above one million is
/// [`Error::StepObservationMismatch`](super::Error::StepObservationMismatch),
/// since no gate could reach such a threshold.
pub fn account_work(trace: &StepTrace, layers: u16) -> Result<WorkAccount, super::Error> {
    let requested = trace.invocation.requested_steps;
    if requested == 0 || requested > super::TRAINED_DEPTH || layers == 0 {
        return Err(super::Error::DepthOutOfRange);
    }
    let is_count_valid = (1..=requested).contains(&trace.executed_steps)
        && (1..=trace.executed_steps).contains(&trace.selected_step);
    if !is_count_valid {
        return Err(super::Error::StepCountInvalid);
    }
    let executed = usize::from(trace.executed_steps);
    let is_gate_shape_valid = trace.gates_ppm.is_empty() || trace.gates_ppm.len() == executed;
    let is_gate_range_valid = trace.gates_ppm.iter().all(|gate| *gate <= 1_000_000);
    let is_threshold_valid = !matches!(
        trace.invocation.exit,
        ExitPolicy::LearnedThreshold(threshold_ppm) if threshold_ppm > 1_000_000
    );
    if trace.decode.len() != executed
        || !is_gate_shape_valid
        || !is_gate_range_valid
        || !is_threshold_valid
    {
        return Err(super::Error::StepObservationMismatch);
    }
    let is_stopped_early = trace.executed_steps < requested;
    if is_stopped_early && !is_stop_consistent(trace) {
        return Err(super::Error::TraceInconsistent);
    }
    let block_applications_per_token = u32::from(trace.executed_steps)
        .checked_mul(u32::from(layers))
        .ok_or(super::Error::WorkOverflow)?;
    let is_early_termination =
        is_stopped_early && matches!(trace.termination, Termination::Completed);
    let saved_steps = if is_early_termination {
        requested
            .checked_sub(trace.executed_steps)
            .ok_or(super::Error::StepCountInvalid)?
    } else {
        0
    };
    debug_assert!(trace.selected_step <= trace.executed_steps);
    debug_assert!(!is_early_termination || trace.evidence == ExitEvidence::RuntimeStopped);
    Ok(WorkAccount {
        requested_steps: requested,
        executed_steps: trace.executed_steps,
        selected_step: trace.selected_step,
        block_applications_per_token,
        is_early_termination,
        saved_steps,
    })
}

const fn is_stop_consistent(trace: &StepTrace) -> bool {
    let is_runtime_stop = matches!(trace.evidence, ExitEvidence::RuntimeStopped);
    let is_completed = matches!(trace.termination, Termination::Completed);
    let is_threshold = matches!(trace.invocation.exit, ExitPolicy::LearnedThreshold(_));
    // A completed fixed-depth run must execute its full requested depth.
    is_runtime_stop && (is_threshold || !is_completed)
}
