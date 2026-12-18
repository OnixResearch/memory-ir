#[test]
fn each_step_refreshes_authority_and_completed_replay_calls_nothing() -> super::fixtures::TestResult
{
    let mut ports = super::adapter::Fake::default();
    let mut state = super::fixtures::session()?;
    for count in 1..=3 {
        let attempt =
            neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
        assert_eq!(attempt.failure, None);
        assert!(attempt.returned.is_some());
        assert_eq!(attempt.state.observations().len(), count);
        state = attempt.state;
    }
    assert!(state.is_complete());
    assert_eq!(
        ports.calls,
        [
            "authority",
            "fence",
            "authority",
            "disable",
            "authority",
            "fallback"
        ]
    );
    let replay = neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
    assert_eq!(replay.state, state);
    assert_eq!(replay.returned, None);
    assert_eq!(ports.calls.len(), 6);
    Ok(())
}

#[test]
fn missing_authority_denial_and_snapshot_drift_call_no_effect() -> super::fixtures::TestResult {
    let state = super::fixtures::session()?;
    let cases = [
        (
            super::adapter::Fake {
                authority_error: Some(super::fixtures::PortFailure::MissingCapability),
                ..Default::default()
            },
            super::fixtures::Failure::AuthorityPort(
                super::fixtures::PortFailure::MissingCapability,
            ),
        ),
        (
            super::adapter::Fake {
                deny: true,
                ..Default::default()
            },
            super::fixtures::Failure::Denied(super::fixtures::CoreError::AuthorityDenied),
        ),
        (
            super::adapter::Fake {
                stale: true,
                ..Default::default()
            },
            super::fixtures::Failure::Denied(super::fixtures::CoreError::SnapshotDrift),
        ),
    ];
    for (mut ports, failure) in cases {
        let attempt =
            neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
        assert_eq!(attempt.failure, Some(failure));
        assert_eq!(attempt.state, state);
        assert_eq!(ports.calls, ["authority"]);
        assert_eq!(ports.effects, 0);
    }
    Ok(())
}

#[test]
fn revocation_between_steps_preserves_fence_and_prevents_disable() -> super::fixtures::TestResult {
    let mut ports = super::adapter::Fake::default();
    let fenced = neural_stream_memory_ir_shell::materialization::execute_next(
        &mut ports,
        &super::fixtures::session()?,
    )
    .state;
    ports.deny = true;
    let denied = neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &fenced);
    assert_eq!(denied.state, fenced);
    assert!(ports.fenced);
    assert!(!ports.disabled);
    assert_eq!(ports.calls, ["authority", "fence", "authority"]);
    Ok(())
}

#[test]
fn effect_boundary_revocation_and_expiry_produce_no_success_observation()
-> super::fixtures::TestResult {
    let cases = [
        super::adapter::Fake {
            revoked: true,
            ..Default::default()
        },
        super::adapter::Fake {
            boundary_time: Some(110),
            ..Default::default()
        },
    ];
    let state = super::fixtures::session()?;
    for mut ports in cases {
        let attempt =
            neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
        assert_eq!(
            attempt.failure,
            Some(super::fixtures::Failure::EffectUnknown(
                super::fixtures::PortFailure::AuthorityRevoked
            ))
        );
        assert_eq!(attempt.returned, None);
        assert_eq!(attempt.state, state);
        assert_eq!(ports.effects, 0);
    }
    Ok(())
}

#[test]
fn corrupt_observations_are_retained_but_never_accepted() -> super::fixtures::TestResult {
    let mut ports = super::adapter::Fake {
        corrupt: true,
        ..Default::default()
    };
    let state = super::fixtures::session()?;
    let attempt = neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
    assert_eq!(
        attempt.failure,
        Some(super::fixtures::Failure::RejectedObservation(
            super::fixtures::CoreError::ObservationMismatch
        ))
    );
    assert!(attempt.returned.is_some());
    assert_eq!(attempt.state, state);
    assert_eq!(ports.calls, ["authority", "fence"]);
    Ok(())
}

#[test]
fn uncertain_effects_stop_and_exact_reconciliation_does_not_repeat_mutation()
-> super::fixtures::TestResult {
    for failure in [
        super::fixtures::PortFailure::Timeout,
        super::fixtures::PortFailure::Cancelled,
    ] {
        let mut ports = super::adapter::Fake {
            effect_error: Some(failure),
            ..Default::default()
        };
        let state = super::fixtures::session()?;
        let attempt =
            neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
        assert_eq!(attempt.state, state);
        assert_eq!(
            attempt.failure,
            Some(super::fixtures::Failure::EffectUnknown(failure))
        );
        assert_eq!(attempt.returned, None);
        assert_eq!(ports.calls, ["authority", "fence"]);
        assert!(ports.fenced);
        ports.effect_error = None;
        let reconciled =
            neural_stream_memory_ir_shell::materialization::execute_next(&mut ports, &state);
        assert_eq!(reconciled.failure, None);
        assert_eq!(reconciled.state.observations().len(), 1);
        assert_eq!(ports.effects, 1);
        assert_eq!(ports.calls, ["authority", "fence", "authority", "fence"]);
    }
    Ok(())
}
