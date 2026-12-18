//! Admission of observed scalar-pilot metadata, not tensor custody or authority.

/// Frozen optimizer step count. No search or replacement of refused gradients.
pub const STEP_COUNT: usize = 200;
/// Exact admitted training corpus size.
pub const SAMPLE_COUNT: u64 = 32;
/// Fixed research rate, independent of the generic conductor's lower ceiling.
pub const LEARNING_RATE: f64 = 0.4;
/// Existing numeric-referee strict error ceiling.
pub const GRADIENT_TOLERANCE: f64 = 1e-6;

/// Properties measured by the tensor adapter; payloads stay outside the core.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TensorFacts {
    /// Actual number of parameters in the declared weight/bias order.
    pub element_count: u64,
    /// Whether every decoded parameter is finite.
    pub all_finite: bool,
    /// Maximum absolute magnitude measured over the complete tensor.
    pub maximum_magnitude: f64,
}

/// One actual pre-update observation. This is not an execution credential.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Mean squared loss before this update, not after it.
    pub loss: f64,
    /// Maximum absolute difference from the numeric referee.
    pub gradient_error: f64,
}

/// Decoded producer claims. The shell must separately authenticate execution.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    /// Whether the producer reports the whole frozen operation completed.
    pub is_completed: bool,
    /// Number of successful optimizer updates reported by the producer.
    pub step_count: u64,
    /// Number of training rows used in each full batch.
    pub sample_count: u64,
    /// Fixed learning rate used by this operation.
    pub learning_rate: f64,
    /// Ordered complete observations, one per successful update.
    pub observations: alloc::vec::Vec<Step>,
}

/// Admitted numerical summary, never a training witness or promotion permit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Number of checked step observations.
    pub step_count: u64,
    /// Maximum observed numeric-referee error.
    pub maximum_gradient_error: f64,
    /// Loss before the first update.
    pub initial_loss: f64,
    /// Loss before the last update; the final model loss was not measured here.
    pub last_pre_update_loss: f64,
}

/// Rejection of numerical claims, separate from transport or authentication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Shape, finiteness, or parameter magnitude differs from the scalar model.
    Tensor,
    /// Completion, sample count, step count, or rate differs from the frozen run.
    Recipe,
    /// The ordered transcript is incomplete or has extra steps.
    Transcript,
    /// Reported work exceeds the supplied optimizer-step ceiling.
    ResourceLimit,
    /// A loss is non-finite, negative, or above the bounded binary-target MSE.
    Loss,
    /// The numeric referee refused a step or its error is invalid.
    Referee,
}

/// Revalidate observed numerical facts without reading or storing tensor bytes.
///
/// Passing this function proves only consistency of the supplied facts. It does
/// not authenticate the producer, inputs, parameters, execution, or authority.
pub fn admit(facts: TensorFacts, trace: &Trace, maximum_step_count: u64) -> Result<Summary, Error> {
    let has_invalid_values = !facts.all_finite || !facts.maximum_magnitude.is_finite();
    let has_invalid_shape =
        facts.element_count != 2 || !(0.0..=1_000_000.0).contains(&facts.maximum_magnitude);
    if has_invalid_values || has_invalid_shape {
        return Err(Error::Tensor);
    }
    let is_incomplete = !trace.is_completed || usize::try_from(trace.step_count) != Ok(STEP_COUNT);
    let has_wrong_recipe = trace.sample_count != SAMPLE_COUNT
        || trace.learning_rate.to_bits() != LEARNING_RATE.to_bits();
    if is_incomplete || has_wrong_recipe {
        return Err(Error::Recipe);
    }
    if trace.step_count > maximum_step_count {
        return Err(Error::ResourceLimit);
    }
    if trace.observations.len() != STEP_COUNT {
        return Err(Error::Transcript);
    }
    assert_eq!(trace.observations.len(), STEP_COUNT);
    let maximum_gradient_error = check_steps(&trace.observations)?;
    assert!(maximum_gradient_error < GRADIENT_TOLERANCE);
    Ok(Summary {
        step_count: trace.step_count,
        maximum_gradient_error,
        initial_loss: trace.observations[0].loss,
        last_pre_update_loss: trace.observations.last().ok_or(Error::Transcript)?.loss,
    })
}

fn check_steps(observations: &[Step]) -> Result<f64, Error> {
    assert_eq!(observations.len(), STEP_COUNT);
    let mut maximum = 0.0_f64;
    for step in observations {
        if !step.loss.is_finite() || !(0.0..=1.0).contains(&step.loss) {
            return Err(Error::Loss);
        }
        if !step.gradient_error.is_finite()
            || !(0.0..GRADIENT_TOLERANCE).contains(&step.gradient_error)
        {
            return Err(Error::Referee);
        }
        maximum = maximum.max(step.gradient_error);
    }
    Ok(maximum)
}
