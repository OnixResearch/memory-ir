type Session = neural_stream_memory_ir_core::materialization::quiescence::Session;
type Request = neural_stream_memory_ir_core::materialization::quiescence::Request;
type Facts = neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts;
type Command = neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan;
type Observation = neural_stream_memory_ir_core::materialization::quiescence::Observation;
type Effect = neural_stream_memory_ir_core::materialization::quiescence::EffectResult;
type Step = neural_stream_memory_ir_core::materialization::quiescence::Step;
type Error = neural_stream_memory_ir_core::materialization::quiescence::Error;

fn request() -> Request {
    Request {
        identity: super::fixtures::identity(30),
        snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
            epoch: super::fixtures::identity(31),
            identity: super::fixtures::identity(32),
            policy: super::fixtures::identity(33),
        },
        cohort: super::fixtures::identity(34),
        resources: super::fixtures::identity(35),
        budget: super::fixtures::identity(36),
    }
}

fn session() -> super::fixtures::TestResult<Session> {
    neural_stream_memory_ir_core::materialization::quiescence::begin(
        &super::fixtures::manifest()?,
        request(),
    )
    .map_err(|error| format!("{error:?}"))
}

fn command(state: &Session) -> super::fixtures::TestResult<Command> {
    state
        .command()
        .ok_or_else(|| "expected pending command".into())
}

fn facts(command: Command) -> Facts {
    Facts {
        command,
        snapshot: command.scope.request.snapshot,
        decision: super::fixtures::identity(40),
        allowed: true,
        observed_at: 100,
        current_time: 100,
        valid_until: 101,
    }
}

const fn observation(command: Command) -> Observation {
    let (result, id) = match command.step {
        Step::FenceRoutes => (Effect::RoutesFenced, 50),
        Step::DisableAdapter => (Effect::AdapterDisabled { remaining: 0 }, 51),
        Step::ObserveFallback => (
            Effect::FallbackObserved {
                identity: command.scope.fallback.identity,
                adapter_omitted: true,
            },
            52,
        ),
    };
    Observation {
        command,
        decision: super::fixtures::identity(40),
        receipt: super::fixtures::identity(id),
        result,
    }
}

fn advance(state: &Session) -> super::fixtures::TestResult<Session> {
    let pending = command(state)?;
    let permit =
        neural_stream_memory_ir_core::materialization::quiescence::authorize(state, facts(pending))
            .map_err(|error| format!("{error:?}"))?;
    neural_stream_memory_ir_core::materialization::quiescence::observe(
        state,
        permit,
        observation(pending),
    )
    .map_err(|error| format!("{error:?}"))
}

#[test]
fn exact_three_step_progress_preserves_prior_observations() -> super::fixtures::TestResult {
    let start = session()?;
    let fenced = advance(&start)?;
    let disabled = advance(&fenced)?;
    let complete = advance(&disabled)?;
    assert_eq!(command(&start)?.step, Step::FenceRoutes);
    assert_eq!(command(&fenced)?.step, Step::DisableAdapter);
    assert_eq!(command(&disabled)?.step, Step::ObserveFallback);
    assert_eq!(
        command(&disabled)?.previous,
        Some(super::fixtures::identity(51))
    );
    assert!(start.observations().is_empty());
    assert_eq!(complete.observations().len(), 3);
    assert!(complete.is_complete());
    assert_eq!(complete.command(), None);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::quiescence::authorize(
            &complete,
            facts(command(&start)?)
        ),
        Err(Error::Complete)
    );
    Ok(())
}

#[test]
fn missing_request_identities_fail_before_any_command() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    for index in 0..7 {
        let mut missing = request();
        let fields = [
            &mut missing.identity,
            &mut missing.snapshot.epoch,
            &mut missing.snapshot.identity,
            &mut missing.snapshot.policy,
            &mut missing.cohort,
            &mut missing.resources,
            &mut missing.budget,
        ];
        *fields[index] = super::fixtures::identity(0);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::quiescence::begin(&manifest, missing),
            Err(Error::InvalidRequest)
        );
    }
    assert!(manifest.bindings().tensor.bytes > 0);
    Ok(())
}

#[test]
fn changed_authority_scope_and_time_fail_closed() -> super::fixtures::TestResult {
    let state = session()?;
    let valid = facts(command(&state)?);
    let mut denied = valid;
    denied.allowed = false;
    let mut empty = valid;
    empty.decision = super::fixtures::identity(0);
    let mut wrong_step = valid;
    wrong_step.command.step = Step::DisableAdapter;
    let mut drift = valid;
    drift.snapshot.epoch = super::fixtures::identity(99);
    let mut future = valid;
    future.observed_at = 101;
    let mut expired = valid;
    expired.current_time = 101;
    for (input, expected) in [
        (denied, Error::AuthorityDenied),
        (empty, Error::AuthorityDenied),
        (wrong_step, Error::AuthorityDenied),
        (drift, Error::SnapshotDrift),
        (future, Error::AuthorityTime),
        (expired, Error::AuthorityTime),
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::quiescence::authorize(&state, input),
            Err(expected)
        );
    }
    assert!(state.observations().is_empty());
    Ok(())
}

// An authorization permit cannot be replayed against another request's command.
#[test]
fn dispatch_permit_is_bound_to_its_exact_command() -> super::fixtures::TestResult {
    let original = session()?;
    let permit = neural_stream_memory_ir_core::materialization::quiescence::authorize(
        &original,
        facts(command(&original)?),
    )
    .map_err(|error| format!("{error:?}"))?;
    let mut alternate_request = request();
    alternate_request.identity = super::fixtures::identity(99);
    let alternate = neural_stream_memory_ir_core::materialization::quiescence::begin(
        &super::fixtures::manifest()?,
        alternate_request,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::quiescence::observe(
            &alternate,
            permit,
            observation(command(&alternate)?),
        ),
        Err(Error::ObservationMismatch)
    );
    Ok(())
}

#[test]
fn corrupt_or_replayed_receipts_never_advance_progress() -> super::fixtures::TestResult {
    let state = advance(&session()?)?;
    let pending = command(&state)?;
    let valid = observation(pending);
    let permit = neural_stream_memory_ir_core::materialization::quiescence::authorize(
        &state,
        facts(pending),
    )
    .map_err(|error| format!("{error:?}"))?;
    let mut cases = [valid; 6];
    cases[0].receipt = super::fixtures::identity(0);
    cases[1].receipt = super::fixtures::identity(50);
    cases[2].decision = super::fixtures::identity(99);
    cases[3].command.previous = None;
    cases[4].command.scope.manifest = super::fixtures::identity(99);
    cases[5].result = Effect::AdapterDisabled { remaining: 1 };
    for invalid in cases {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::quiescence::observe(
                &state, permit, invalid
            ),
            Err(Error::ObservationMismatch)
        );
    }
    assert_eq!(state.observations().len(), 1);
    Ok(())
}

#[test]
fn wrong_fallback_or_adapter_reuse_cannot_complete() -> super::fixtures::TestResult {
    let state = advance(&advance(&session()?)?)?;
    let pending = command(&state)?;
    let permit = neural_stream_memory_ir_core::materialization::quiescence::authorize(
        &state,
        facts(pending),
    )
    .map_err(|error| format!("{error:?}"))?;
    for (identity, adapter_omitted) in [
        (super::fixtures::identity(99), true),
        (pending.scope.fallback.identity, false),
    ] {
        let mut invalid = observation(pending);
        invalid.result = Effect::FallbackObserved {
            identity,
            adapter_omitted,
        };
        assert_eq!(
            neural_stream_memory_ir_core::materialization::quiescence::observe(
                &state, permit, invalid
            ),
            Err(Error::ObservationMismatch)
        );
    }
    assert!(!state.is_complete());
    Ok(())
}
