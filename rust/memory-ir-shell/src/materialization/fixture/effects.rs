//! Fixture quiescence effects: authority, fence, disable, and fallback ports.
//!
//! These observe bounded local state. They authenticate nothing, grant no
//! authority, and contact no production service.

type Observation = neural_stream_memory_ir_core::materialization::quiescence::Observation;
type Dispatch = neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch;
type Plan = neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan;
type Facts = neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts;
type Effect = neural_stream_memory_ir_core::materialization::quiescence::EffectResult;
type Session = neural_stream_memory_ir_core::materialization::quiescence::Session;
type AdapterManifest = neural_stream_memory_ir_core::materialization::AdapterManifest;
type PortFailure = super::super::PortFailure;

/// Derive one content-bound fixture receipt for a step and its predecessor.
fn receipt(
    step: u8,
    previous: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut hasher = blake3::Hasher::new_derive_key("neural-stream parametric fixture receipt v1");
    hasher.update(&[step]);
    if let Some(previous) = previous {
        hasher.update(&previous.digest_bytes());
    }
    let value = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *hasher.finalize().as_bytes(),
    );
    debug_assert_ne!(value.digest_bytes(), [0; 32]);
    debug_assert!(step >= 1);
    value
}

impl super::PilotHost {
    /// Record one authority observation attempt.
    const fn record_authority_check(&mut self) {
        self.authority_checks = self.authority_checks.saturating_add(1);
    }

    /// Whether the configured attempt must refuse current authority.
    const fn refused_authority(&self) -> bool {
        debug_assert!(self.authority_checks >= 1);
        debug_assert!(self.fenced <= 1);
        match self.deny_authority_at {
            Some(attempt) => attempt == self.authority_checks,
            None => false,
        }
    }

    /// Record one observed route fence.
    const fn record_fence(&mut self) {
        self.fenced = self.fenced.saturating_add(1);
    }

    /// Record one observed adapter disablement; nothing remains in flight.
    const fn record_disable(&mut self) {
        self.disabled = self.disabled.saturating_add(1);
        self.in_flight = 0;
    }

    /// Record one observed fallback execution.
    const fn record_fallback(&mut self) {
        self.fallbacks = self.fallbacks.saturating_add(1);
    }

    /// Build one bound observation for a returned effect.
    fn observe_effect(&self, permit: Dispatch, step: u8, result: Effect) -> Observation {
        let command = permit.command();
        assert_ne!(command.scope.manifest.digest_bytes(), [0; 32]);
        Observation {
            command,
            decision: permit.decision(),
            receipt: receipt(step, command.previous),
            result,
        }
    }
}

impl super::super::AuthorityPort for super::PilotHost {
    fn current_authority(&mut self, command: Plan) -> Result<Facts, PortFailure> {
        self.record_authority_check();
        if self.refused_authority() {
            return Err(PortFailure::AuthorityRevoked);
        }
        let time = i64::from(self.authority_checks);
        let facts = Facts {
            command,
            snapshot: command.scope.request.snapshot,
            decision: super::identity(0x41),
            allowed: true,
            observed_at: time,
            current_time: time,
            valid_until: time.saturating_add(10),
        };
        debug_assert!(is_authority_window_open(&facts));
        Ok(facts)
    }
}

/// Whether the observed authority facts are inside their validity window.
const fn is_authority_window_open(facts: &Facts) -> bool {
    facts.observed_at < facts.valid_until
}

impl super::super::RouteFencePort for super::PilotHost {
    fn fence_routes(&mut self, permit: Dispatch) -> Result<Observation, PortFailure> {
        // One host fences its one adapter once; a second fence is refused.
        if self.fenced >= 1 {
            return Err(PortFailure::Unavailable);
        }
        self.record_fence();
        Ok(self.observe_effect(permit, 1, Effect::RoutesFenced))
    }
}

impl super::super::DisablePort for super::PilotHost {
    fn disable_adapter(&mut self, permit: Dispatch) -> Result<Observation, PortFailure> {
        self.record_disable();
        Ok(self.observe_effect(permit, 2, Effect::AdapterDisabled { remaining: 0 }))
    }
}

impl super::super::FallbackPort for super::PilotHost {
    fn observe_fallback(&mut self, permit: Dispatch) -> Result<Observation, PortFailure> {
        self.record_fallback();
        Ok(self.observe_effect(
            permit,
            3,
            Effect::FallbackObserved {
                identity: permit.command().scope.fallback.identity,
                adapter_omitted: true,
            },
        ))
    }
}

/// Everything one bounded fallback attempt needs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FallbackInput<'a> {
    /// Structurally admitted candidate manifest.
    pub manifest: &'a AdapterManifest,
    /// Lifecycle facts already observed through the routing core.
    pub promotion_denied: bool,
    /// Whether a fenced adapter is denied a route.
    pub fenced_denied: bool,
}

/// Execute the observed fence, disable, and fallback sequence.
pub fn fallback_sequence(
    input: FallbackInput<'_>,
    artifacts: &super::Artifacts,
) -> Result<super::FallbackRow, super::Failure> {
    let mut host = super::PilotHost::new(artifacts.clone());
    let mut state = super::study::quiescence_session(input.manifest)?;
    let mut steps = Vec::with_capacity(3);
    for expected in ["fence-routes", "disable-adapter", "observe-fallback"] {
        let attempt = super::super::execute_next(&mut host, &state);
        if attempt.failure.is_some()
            || attempt.state.observations().len() != state.observations().len().saturating_add(1)
        {
            return Err(super::Failure::Control);
        }
        steps.push(expected);
        state = attempt.state;
    }
    let is_complete = state.is_complete();
    let is_replay_quiet = {
        let checks = host.authority_checks();
        let replay = super::super::execute_next(&mut host, &state);
        replay.state.observations() == state.observations()
            && host.authority_checks() == checks
            && replay.failure.is_none()
    };
    let is_refused = denied_step_is_blocked(input.manifest, artifacts)?;
    if !is_complete || !is_replay_quiet || !is_refused {
        return Err(super::Failure::Control);
    }
    assert_eq!(steps.len(), 3);
    debug_assert_eq!(host.fenced(), 1);
    Ok(super::FallbackRow {
        steps,
        authority_checks: host.authority_checks(),
        in_flight_after_disable: host.in_flight(),
        is_complete,
        replay_made_no_port_calls: is_replay_quiet,
        adapter_denied_after_disable: input.fenced_denied,
        promotion_attempt_denied: input.promotion_denied,
        promotion_state: "trained-unverified",
    })
}

fn denied_step_is_blocked(
    manifest: &AdapterManifest,
    artifacts: &super::Artifacts,
) -> Result<bool, super::Failure> {
    let mut denied = super::PilotHost::new(artifacts.clone());
    denied.deny_authority_at(2);
    let mut state: Session = super::study::quiescence_session(manifest)?;
    state = super::super::execute_next(&mut denied, &state).state;
    let refused = super::super::execute_next(&mut denied, &state);
    let is_refused = matches!(
        refused.failure,
        Some(super::super::Failure::AuthorityPort(
            PortFailure::AuthorityRevoked
        ))
    ) && denied.fenced() == 1
        && denied.disabled() == 0
        && refused.state.observations() == state.observations();
    assert_eq!(denied.fenced(), 1);
    debug_assert_eq!(denied.fallbacks(), 0);
    Ok(is_refused)
}

/// Deterministic controls over one observed fallback sequence.
pub fn fallback_controls(fallback: &super::FallbackRow) -> Vec<super::Control> {
    let controls = vec![
        super::control(
            "ordered-fence-disable-fallback",
            fallback.steps == ["fence-routes", "disable-adapter", "observe-fallback"],
        ),
        super::control("per-step-authority-checks", fallback.authority_checks == 3),
        super::control(
            "disable-observes-zero-in-flight",
            fallback.in_flight_after_disable == 0,
        ),
        super::control(
            "completed-state-makes-no-port-calls",
            fallback.replay_made_no_port_calls,
        ),
        super::control("fallback-omits-disabled-adapter", fallback.is_complete),
        super::control(
            "trained-receipt-is-not-promoted",
            fallback.promotion_state == "trained-unverified" && fallback.promotion_attempt_denied,
        ),
    ];
    assert_eq!(controls.len(), 6);
    debug_assert!(controls.iter().all(|row| !row.name.is_empty()));
    controls
}
