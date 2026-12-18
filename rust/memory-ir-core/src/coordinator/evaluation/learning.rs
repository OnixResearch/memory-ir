/// Preregistered progress signal of one arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgressSignal {
    /// Fixed measurement history.
    pub history: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen metric.
    pub metric: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Model identity before adaptation.
    pub before_model: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Model identity after adaptation.
    pub after_model: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External observation path.
    pub observation_path: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum measurements across both observations.
    pub budget_count: u32,
    /// Minimum score gain that exceeds measurement noise.
    pub noise_margin_ppm: u32,
}

/// Progress signal or explicit exclusion declared before evaluation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressDeclaration {
    /// The arm uses no progress signal.
    Excluded,
    /// The arm uses the declared signal.
    Signal(ProgressSignal),
}

/// Where a measurement came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementSource {
    /// External observation through the declared path.
    External,
    /// A model-authored note or self-report.
    ModelReport,
}

/// One observed score on a measurement history.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Measurement {
    /// Measurement history.
    pub history: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Metric.
    pub metric: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Measured model.
    pub model: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observation path.
    pub observation_path: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Source of the measurement.
    pub source: MeasurementSource,
    /// Score in parts per million.
    pub score_ppm: u32,
    /// Prediction error or novelty; never evidence of progress.
    pub surprise_ppm: u32,
    /// Measurements consumed.
    pub measurement_count: u32,
}

/// Before and after observations under one declared signal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Comparison {
    /// Observation of the before model.
    pub before: Measurement,
    /// Observation of the after model.
    pub after: Measurement,
}

/// Why a progress claim was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressRejection {
    /// The arm declared no progress signal.
    Excluded,
    /// A measurement is a model report, not an external observation.
    UnsupportedReport,
    /// The histories differ from the declared history, or the declared history
    /// is absent.
    ChangedHistory,
    /// The metrics differ from the declared metric, or the declared metric is
    /// absent.
    ChangedMetric,
    /// The measured models differ from the declared identities, or a declared
    /// model is absent.
    ModelMismatch,
    /// A measurement used another observation path, or the declared path is
    /// absent.
    ObservationMismatch,
    /// A measurement consumed no measurements, so it observed nothing.
    EmptyMeasurement,
    /// Measurements exceeded the declared budget.
    OverBudget,
    /// The score change stayed within noise or regressed.
    NoImprovement,
    /// A score or the declared noise margin exceeds one million parts per
    /// million.
    ScoreOutOfRange,
}

/// Progress evidence verdict. It never grants eligibility or authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressVerdict {
    /// Measured improvement for this history and metric only.
    Improved {
        /// Measured gain in parts per million.
        gain_ppm: u32,
    },
    /// Identical scores: a valid zero-progress observation.
    NoChange,
    /// The claim is rejected.
    Rejected(ProgressRejection),
}

/// Assess a progress claim from explicit declared facts and observations.
///
/// The all-zero digest is the absent identity: a signal that declares it as
/// its history, metric, before or after model, or observation path binds
/// nothing and matches no measurement, even one naming the same absent
/// identity, so the claim is rejected for that field.
///
/// Scores and the noise margin are parts per million: a value above one
/// million is [`ProgressRejection::ScoreOutOfRange`], checked first once a
/// signal is declared.
///
/// A measurement that consumed no measurements observed nothing: either side
/// empty is [`ProgressRejection::EmptyMeasurement`], whatever the budget.
#[must_use]
pub fn assess_progress(
    declaration: &ProgressDeclaration,
    comparison: &Comparison,
) -> ProgressVerdict {
    let ProgressDeclaration::Signal(signal) = declaration else {
        return ProgressVerdict::Rejected(ProgressRejection::Excluded);
    };
    if let Err(rejection) = check_binding(signal, comparison) {
        return ProgressVerdict::Rejected(rejection);
    }
    let before = comparison.before.score_ppm;
    let after = comparison.after.score_ppm;
    if before == after {
        return ProgressVerdict::NoChange;
    }
    match after.checked_sub(before) {
        Some(gain_ppm) if gain_ppm > signal.noise_margin_ppm => {
            ProgressVerdict::Improved { gain_ppm }
        }
        Some(_) | None => ProgressVerdict::Rejected(ProgressRejection::NoImprovement),
    }
}

pub(super) fn check_binding(
    signal: &ProgressSignal,
    comparison: &Comparison,
) -> Result<(), ProgressRejection> {
    let pair = [comparison.before, comparison.after];
    let is_in_range =
        signal.noise_margin_ppm <= 1_000_000 && pair.iter().all(|item| item.score_ppm <= 1_000_000);
    if !is_in_range {
        return Err(ProgressRejection::ScoreOutOfRange);
    }
    if pair
        .iter()
        .any(|item| item.source == MeasurementSource::ModelReport)
    {
        return Err(ProgressRejection::UnsupportedReport);
    }
    if is_unbound(signal.history) || pair.iter().any(|item| item.history != signal.history) {
        return Err(ProgressRejection::ChangedHistory);
    }
    if is_unbound(signal.metric) || pair.iter().any(|item| item.metric != signal.metric) {
        return Err(ProgressRejection::ChangedMetric);
    }
    if is_unbound(signal.before_model)
        || is_unbound(signal.after_model)
        || comparison.before.model != signal.before_model
        || comparison.after.model != signal.after_model
    {
        return Err(ProgressRejection::ModelMismatch);
    }
    if is_unbound(signal.observation_path)
        || pair
            .iter()
            .any(|item| item.observation_path != signal.observation_path)
    {
        return Err(ProgressRejection::ObservationMismatch);
    }
    if pair.iter().any(|item| item.measurement_count == 0) {
        return Err(ProgressRejection::EmptyMeasurement);
    }
    let used = comparison
        .before
        .measurement_count
        .checked_add(comparison.after.measurement_count);
    if used.is_none_or(|count| count > signal.budget_count) {
        return Err(ProgressRejection::OverBudget);
    }
    debug_assert_eq!(comparison.before.history, comparison.after.history);
    debug_assert_eq!(comparison.before.metric, comparison.after.metric);
    Ok(())
}

/// Whether an identity is the all-zero absent sentinel.
fn is_unbound(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}
