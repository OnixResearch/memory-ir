/// Precise failure stage. None of these variants claims an observed success.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// No protected effect was dispatched because authority observation failed.
    AuthorityPort(super::PortFailure),
    /// No protected effect was dispatched because the core denied the request.
    Denied(neural_stream_memory_ir_core::materialization::quiescence::Error),
    /// A dispatched effect returned an error. Its external outcome is unknown.
    EffectUnknown(super::PortFailure),
    /// An observation was returned, but its meaning or binding was rejected.
    RejectedObservation(neural_stream_memory_ir_core::materialization::quiescence::Error),
}

/// One bounded shell attempt, not a promotion or reproducible-build receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attempt {
    /// Accepted progress only. An error leaves the supplied state unchanged.
    pub state: neural_stream_memory_ir_core::materialization::quiescence::Session,
    /// Returned observation, including one rejected by the core.
    pub returned: Option<neural_stream_memory_ir_core::materialization::quiescence::Observation>,
    /// Exact failure boundary, if present.
    pub failure: Option<Failure>,
}

/// Execute at most one step through injected ports, with no automatic retry.
///
/// Completed-state replay makes no port calls. After an uncertain effect,
/// callers must reconcile the same command through the adapter's durable
/// idempotency record and obtain fresh authority. A restart cannot imply success.
// r[impl parametric_memory.boundary]
pub fn execute_next<P>(
    ports: &mut P,
    state: &neural_stream_memory_ir_core::materialization::quiescence::Session,
) -> Attempt
where
    P: super::AuthorityPort + super::RouteFencePort + super::DisablePort + super::FallbackPort,
{
    let mut attempt = Attempt {
        state: state.clone(),
        returned: None,
        failure: None,
    };
    let Some(command) = state.command() else {
        return attempt;
    };
    let facts = match ports.current_authority(command) {
        Ok(facts) => facts,
        Err(error) => {
            attempt.failure = Some(Failure::AuthorityPort(error));
            return attempt;
        }
    };
    let permit =
        match neural_stream_memory_ir_core::materialization::quiescence::authorize(state, facts) {
            Ok(permit) => permit,
            Err(error) => {
                attempt.failure = Some(Failure::Denied(error));
                return attempt;
            }
        };
    debug_assert!(!state.is_complete());
    debug_assert_eq!(permit.command(), command);
    execute_permit(ports, permit, attempt).unwrap_or_else(|error| Attempt {
        state: state.clone(),
        returned: None,
        failure: Some(Failure::EffectUnknown(error)),
    })
}

fn execute_permit<P>(
    ports: &mut P,
    permit: neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch,
    mut attempt: Attempt,
) -> Result<Attempt, super::PortFailure>
where
    P: super::RouteFencePort + super::DisablePort + super::FallbackPort,
{
    let prior_count = attempt.state.observations().len();
    debug_assert!(prior_count < 3);
    let returned = match permit.command().step {
        neural_stream_memory_ir_core::materialization::quiescence::Step::FenceRoutes => {
            ports.fence_routes(permit)
        }
        neural_stream_memory_ir_core::materialization::quiescence::Step::DisableAdapter => {
            ports.disable_adapter(permit)
        }
        neural_stream_memory_ir_core::materialization::quiescence::Step::ObserveFallback => {
            ports.observe_fallback(permit)
        }
    }?;
    attempt.returned = Some(returned);
    match neural_stream_memory_ir_core::materialization::quiescence::observe(
        &attempt.state,
        permit,
        returned,
    ) {
        Ok(next) => attempt.state = next,
        Err(error) => attempt.failure = Some(Failure::RejectedObservation(error)),
    }
    debug_assert!(attempt.state.observations().len() <= prior_count.saturating_add(1));
    Ok(attempt)
}
