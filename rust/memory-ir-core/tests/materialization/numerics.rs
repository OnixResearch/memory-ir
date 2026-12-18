fn fixture() -> (
    neural_stream_memory_ir_core::materialization::scalar::TensorFacts,
    neural_stream_memory_ir_core::materialization::scalar::Trace,
) {
    (
        neural_stream_memory_ir_core::materialization::scalar::TensorFacts {
            element_count: 2,
            all_finite: true,
            maximum_magnitude: 0.125,
        },
        neural_stream_memory_ir_core::materialization::scalar::Trace {
            is_completed: true,
            step_count: 200,
            sample_count: 32,
            learning_rate: 0.4,
            observations: vec![
                neural_stream_memory_ir_core::materialization::scalar::Step {
                    loss: 0.25,
                    gradient_error: 0.0,
                };
                200
            ],
        },
    )
}

#[test]
fn complete_synthetic_observations_are_not_execution_authority() {
    let (facts, mut trace) = fixture();
    trace.observations[199].loss = 0.125;
    let result = neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, 200)
        .expect("valid metadata");
    assert_eq!(result.step_count, 200);
    assert_eq!(result.initial_loss, 0.25);
    assert_eq!(result.last_pre_update_loss, 0.125);
    assert_eq!(result.maximum_gradient_error, 0.0);

    // The summary reports the largest per-step gradient error, wherever it occurs.
    let (facts, mut trace) = fixture();
    trace.observations[3].gradient_error = 5e-7;
    trace.observations[150].gradient_error = 2e-7;
    let result = neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, 200)
        .expect("valid metadata");
    assert_eq!(result.maximum_gradient_error, 5e-7);
}

#[test]
fn shape_finiteness_and_magnitude_are_independent_checks() {
    for variant in 0..7 {
        let (mut facts, trace) = fixture();
        match variant {
            0 => facts.element_count = 1,
            1 => facts.element_count = 3,
            2 => facts.all_finite = false,
            3 => facts.maximum_magnitude = f64::INFINITY,
            4 => facts.maximum_magnitude = f64::NAN,
            5 => facts.maximum_magnitude = -0.125,
            _ => facts.maximum_magnitude = 1_000_001.0,
        }
        assert_eq!(
            neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, 200),
            Err(neural_stream_memory_ir_core::materialization::scalar::Error::Tensor)
        );
    }
    let (mut facts, trace) = fixture();
    facts.maximum_magnitude = 1_000_000.0;
    assert!(
        neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, 200).is_ok()
    );
}

#[test]
fn recipe_drift_and_resource_overrun_cannot_become_completed_training() {
    for variant in 0..7 {
        let (facts, mut trace) = fixture();
        match variant {
            0 => trace.is_completed = false,
            1 => trace.step_count = 199,
            2 => trace.step_count = 201,
            3 => trace.sample_count = 31,
            4 => trace.learning_rate = 0.1,
            5 => trace.learning_rate = f64::NAN,
            _ => trace.learning_rate = 0.400_000_000_000_000_1,
        }
        assert_eq!(
            neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, 200),
            Err(neural_stream_memory_ir_core::materialization::scalar::Error::Recipe)
        );
    }
    let (facts, trace) = fixture();
    for limit in [0, 199] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::scalar::admit(facts, &trace, limit),
            Err(neural_stream_memory_ir_core::materialization::scalar::Error::ResourceLimit)
        );
    }
}

#[test]
fn missing_extra_and_refused_steps_are_rejected() {
    let (facts, trace) = fixture();
    for count in [0, 199, 201] {
        let mut changed = trace.clone();
        changed.observations = vec![trace.observations[0]; count];
        assert_eq!(
            neural_stream_memory_ir_core::materialization::scalar::admit(facts, &changed, 200),
            Err(neural_stream_memory_ir_core::materialization::scalar::Error::Transcript)
        );
    }
    for error in [-1.0, 1e-6, 1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        for index in [0, 99, 199] {
            let mut changed = trace.clone();
            changed.observations[index].gradient_error = error;
            assert_eq!(
                neural_stream_memory_ir_core::materialization::scalar::admit(facts, &changed, 200),
                Err(neural_stream_memory_ir_core::materialization::scalar::Error::Referee)
            );
        }
    }
    let mut just_below = trace;
    just_below.observations[199].gradient_error = 0.999_999e-6;
    assert!(
        neural_stream_memory_ir_core::materialization::scalar::admit(facts, &just_below, 200)
            .is_ok()
    );
}

#[test]
fn invalid_loss_cannot_hide_in_an_otherwise_complete_transcript() {
    let (facts, trace) = fixture();
    for loss in [-0.001, 1.001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut changed = trace.clone();
        changed.observations[99].loss = loss;
        assert_eq!(
            neural_stream_memory_ir_core::materialization::scalar::admit(facts, &changed, 200),
            Err(neural_stream_memory_ir_core::materialization::scalar::Error::Loss)
        );
    }
    let mut boundary = trace;
    boundary.observations[0].loss = 0.0;
    boundary.observations[199].loss = 1.0;
    assert!(
        neural_stream_memory_ir_core::materialization::scalar::admit(facts, &boundary, 200).is_ok()
    );
}
