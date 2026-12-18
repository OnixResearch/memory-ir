fn facts(
    point: neural_stream_memory_ir_core::pilot::CrashPoint,
    is_commit_durable: bool,
) -> neural_stream_memory_ir_core::pilot::CrashFacts {
    neural_stream_memory_ir_core::pilot::CrashFacts {
        point,
        is_commit_durable,
        is_publication_observed: false,
        is_external_effect_observed: false,
        has_idempotency_record: is_commit_durable,
    }
}

// r[verify memory_pilot.recovery]
#[test]
fn each_crash_point_has_a_distinct_disclosed_class() {
    let classes = [
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::BeforeCommit,
            false,
        ),
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::AfterCommit,
            true,
        ),
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::DuringPublication,
            true,
        ),
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::AfterAcknowledgement,
            true,
        ),
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::DuringDisablement,
            true,
        ),
        (
            neural_stream_memory_ir_core::pilot::CrashPoint::DuringRollback,
            true,
        ),
    ]
    .map(|(point, is_durable)| {
        neural_stream_memory_ir_core::pilot::classify(&facts(point, is_durable))
    });
    let retry = neural_stream_memory_ir_core::pilot::Recovery::Retry;
    let fallback = neural_stream_memory_ir_core::pilot::Recovery::Fallback;
    assert_eq!(
        classes.map(|decision| decision.recovery),
        [
            retry,
            retry,
            fallback,
            retry,
            fallback,
            neural_stream_memory_ir_core::pilot::Recovery::Compensation,
        ]
    );
    assert_eq!(
        classes.map(|decision| decision.is_effect_replay_allowed),
        [true, false, false, false, false, false]
    );
}

// r[verify memory_pilot.recovery]
#[test]
fn crash_after_observed_external_effect_never_replays_or_reverses_it() {
    for point in neural_stream_memory_ir_core::pilot::CRASH_POINTS {
        let mut observed = facts(point, true);
        observed.is_external_effect_observed = true;
        let decision = neural_stream_memory_ir_core::pilot::classify(&observed);
        assert_eq!(
            decision.recovery,
            neural_stream_memory_ir_core::pilot::Recovery::IrreversibleExternalEffect
        );
        assert!(!decision.is_effect_replay_allowed);
    }
}

// r[verify memory_pilot.recovery]
#[test]
fn recorded_idempotency_before_commit_forbids_replay() {
    let mut recorded = facts(
        neural_stream_memory_ir_core::pilot::CrashPoint::BeforeCommit,
        false,
    );
    recorded.has_idempotency_record = true;
    let decision = neural_stream_memory_ir_core::pilot::classify(&recorded);
    assert_eq!(
        decision.recovery,
        neural_stream_memory_ir_core::pilot::Recovery::Retry
    );
    assert!(!decision.is_effect_replay_allowed);
    assert!(!decision.is_memory_restored);
}

// A durable commit forbids treating an unrecorded idempotency marker as fresh.
#[test]
fn durable_commit_before_commit_point_is_not_fresh() {
    let mut durable = facts(
        neural_stream_memory_ir_core::pilot::CrashPoint::BeforeCommit,
        true,
    );
    durable.has_idempotency_record = false;
    let decision = neural_stream_memory_ir_core::pilot::classify(&durable);
    assert_eq!(
        decision.recovery,
        neural_stream_memory_ir_core::pilot::Recovery::Retry
    );
    assert!(!decision.is_memory_restored);
    assert!(!decision.is_effect_replay_allowed);
}

// Publication retries only when the interrupted publication step was observed.
#[test]
fn publication_retries_only_after_an_observed_step() {
    let mut observed = facts(
        neural_stream_memory_ir_core::pilot::CrashPoint::DuringPublication,
        true,
    );
    observed.is_publication_observed = true;
    let decision = neural_stream_memory_ir_core::pilot::classify(&observed);
    assert_eq!(
        decision.recovery,
        neural_stream_memory_ir_core::pilot::Recovery::Retry
    );
    assert!(!decision.is_effect_replay_allowed);
}
