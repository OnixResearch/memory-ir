type Evidence = neural_stream_memory_ir_core::looped::ExitEvidence;
type Exit = neural_stream_memory_ir_core::looped::ExitPolicy;

/// Accounting rows and controls.
pub struct Outcome {
    /// Typed accounted observations.
    pub rows: Vec<super::model::AccountingRow>,
    /// Accounting controls.
    pub controls: Vec<super::Control>,
}

/// Run post-hoc, runtime-stop, fixed-depth, and malformed accounting cases.
#[must_use]
pub fn evaluate() -> Outcome {
    let threshold = Exit::LearnedThreshold(500_000);
    let post_hoc = observed(threshold, 4, Evidence::PostHocSelection);
    let stopped = observed(threshold, 2, Evidence::RuntimeStopped);
    let fixed = observed(Exit::FixedDepth, 4, Evidence::PostHocSelection);
    let rows: Vec<_> = [
        ("threshold-selects-stored-step", &post_hoc),
        ("runtime-stops-before-depth", &stopped),
        ("fixed-depth-four", &fixed),
    ]
    .into_iter()
    .filter_map(|(case, observation)| row(case, observation))
    .collect();
    let settings = super::sample::settings(threshold);
    let short_post_hoc = observed(threshold, 2, Evidence::PostHocSelection);
    let fixed_short = observed(Exit::FixedDepth, 2, Evidence::RuntimeStopped);
    let mut drift = post_hoc.clone();
    drift.trace.invocation.requested_steps = 3;
    let mut overrun = post_hoc.clone();
    overrun.output_tokens = settings.max_output_tokens.saturating_add(1);
    let fixed_settings = super::sample::settings(Exit::FixedDepth);
    let is_saving_absent = rows
        .first()
        .is_some_and(|value| value.executed_steps == 4 && !value.is_early_termination);
    let is_stop_counted = rows
        .get(1)
        .is_some_and(|value| value.executed_steps == 2 && value.saved_steps == 2);
    debug_assert_eq!(settings.invocation.requested_steps, 4);
    debug_assert_eq!(fixed_settings.layers, 24);
    Outcome {
        controls: vec![
            control("typed-observation-recorded", rows.len() == 3),
            control("post-hoc-selection-no-saved-work", is_saving_absent),
            control("post-hoc-short-trace-rejected", {
                crate::looped::account(&short_post_hoc, settings).is_err()
            }),
            control("runtime-stop-reports-executed-depth", is_stop_counted),
            control("fixed-depth-full-execution-required", {
                crate::looped::account(&fixed_short, fixed_settings).is_err()
            }),
            control("invocation-drift-rejected", {
                crate::looped::account(&drift, settings).is_err()
            }),
            control("token-limit-overrun-rejected", {
                crate::looped::account(&overrun, settings).is_err()
            }),
        ],
        rows,
    }
}

fn observed(exit: Exit, executed: u8, evidence: Evidence) -> crate::looped::GenerationObservation {
    let settings = super::sample::settings(exit);
    let trace = super::sample::trace(settings, executed, evidence);
    super::sample::observation(
        trace,
        crate::looped::Decoded::Candidate(Box::new(super::sample::proposal())),
    )
}

fn row(
    case: &'static str,
    observation: &crate::looped::GenerationObservation,
) -> Option<super::model::AccountingRow> {
    let trace = &observation.trace;
    let settings = super::sample::settings(trace.invocation.exit);
    let work = crate::looped::account(observation, settings).ok()?;
    debug_assert_eq!(usize::from(work.executed_steps), trace.decode.len());
    debug_assert!(work.selected_step <= work.executed_steps);
    Some(super::model::AccountingRow {
        case,
        requested_steps: work.requested_steps,
        executed_steps: work.executed_steps,
        selected_step: work.selected_step,
        decode: trace
            .decode
            .iter()
            .copied()
            .map(super::model::decode_label)
            .collect(),
        gates_ppm: trace.gates_ppm.clone(),
        exit_policy: super::model::exit_label(trace.invocation.exit),
        exit_evidence: super::model::evidence_label(trace.evidence),
        cache_policy: super::model::cache_label(trace.invocation.cache),
        termination: super::model::termination_label(trace.termination),
        prompt_tokens: observation.prompt_tokens,
        output_tokens: observation.output_tokens,
        elapsed_micros: observation.elapsed_micros,
        peak_memory_bytes: observation.peak_memory_bytes,
        faults: observation
            .faults
            .iter()
            .copied()
            .map(super::model::fault_label)
            .collect(),
        block_applications_per_token: work.block_applications_per_token,
        is_early_termination: work.is_early_termination,
        saved_steps: work.saved_steps,
    })
}

const fn control(name: &'static str, is_passed: bool) -> super::Control {
    super::Control { name, is_passed }
}
