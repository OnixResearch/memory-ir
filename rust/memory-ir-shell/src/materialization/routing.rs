//! Current-context routing and one bounded inference attempt through ports.

/// Current authoritative facts, never supplied directly by model output.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Facts {
    /// Current request and repository/model/source observations.
    pub request: neural_stream_memory_ir_core::materialization::routing::Request,
    /// Authenticated lifecycle and actual tensor observations.
    pub evidence: neural_stream_memory_ir_core::materialization::routing::Evidence,
    /// Fresh external authority observation.
    pub authority: neural_stream_memory_ir_core::materialization::routing::Authority,
    /// Separately admitted current fallback.
    pub fallback: neural_stream_memory_ir_core::materialization::routing::Fallback,
}

/// Obtain an atomic current snapshot through the application's trust boundary.
pub trait ContextPort {
    /// Validate provenance, authenticity, current epoch, and revocation outside
    /// the core. Never translate a successful load into promotion evidence.
    fn current_context(
        &mut self,
        scope: neural_stream_memory_ir_core::materialization::routing::Scope,
    ) -> Result<Facts, super::PortFailure>;
}

/// Execute exactly the target permitted by the core.
pub trait InferencePort {
    /// Atomically recheck the complete scope, target, authority, expiry, and
    /// fence. Enforce the admitted budget. Keep payloads in actor-owned stores.
    /// Use the complete request as the durable idempotency key. Return errors
    /// for uncertain outcomes; never retry automatically or invent a receipt.
    fn infer(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::routing::Permit,
    ) -> Result<Observation, super::PortFailure>;
}

pub use neural_stream_memory_ir_core::materialization::routing::Observation;

/// Precise failure boundary, not a successful execution receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// No inference occurred because current facts were unavailable.
    Context(super::PortFailure),
    /// No inference occurred because the core denied both paths.
    Denied(neural_stream_memory_ir_core::materialization::routing::Reason),
    /// An attempted effect has an unknown external outcome.
    EffectUnknown(super::PortFailure),
    /// The returned observation is retained but not accepted.
    RejectedObservation,
}

/// One observed shell attempt. A planned route is distinct from its result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attempt {
    /// Core plan, if fact acquisition completed.
    pub decision: Option<neural_stream_memory_ir_core::materialization::routing::Decision>,
    /// Returned observation, including a rejected one.
    pub returned: Option<Observation>,
    /// Accepted advisory output reference, never promotion authority.
    pub accepted: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Precise error, if any.
    pub failure: Option<Failure>,
}

/// Observe fresh context for every request. Never reuse a prior route permit.
// r[impl parametric_memory.routing]
// r[impl parametric_memory.fallback]
pub fn execute<P: ContextPort + InferencePort>(
    ports: &mut P,
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
    scope: neural_stream_memory_ir_core::materialization::routing::Scope,
) -> Attempt {
    let mut attempt = Attempt {
        decision: None,
        returned: None,
        accepted: None,
        failure: None,
    };
    let facts = match ports.current_context(scope) {
        Ok(facts) if facts.request.scope == scope => facts,
        Ok(_) => {
            attempt.failure = Some(Failure::Denied(
                neural_stream_memory_ir_core::materialization::routing::Reason::ObservationMismatch,
            ));
            return attempt;
        }
        Err(error) => {
            attempt.failure = Some(Failure::Context(error));
            return attempt;
        }
    };
    let decision = neural_stream_memory_ir_core::materialization::routing::decide(
        manifest,
        &facts.request,
        facts.evidence,
        facts.authority,
        facts.fallback,
    );
    attempt.decision = Some(decision);
    let permit = match decision {
        neural_stream_memory_ir_core::materialization::routing::Decision::Adapter(permit)
        | neural_stream_memory_ir_core::materialization::routing::Decision::Fallback {
            permit,
            ..
        } => permit,
        neural_stream_memory_ir_core::materialization::routing::Decision::Denied(reason) => {
            attempt.failure = Some(Failure::Denied(reason));
            return attempt;
        }
    };
    debug_assert_eq!(permit.scope(), scope);
    debug_assert!(permit.not_before() < permit.valid_until());
    match ports.infer(permit) {
        Ok(returned) => {
            attempt.returned = Some(returned);
            match neural_stream_memory_ir_core::materialization::routing::observe(permit, returned)
            {
                Ok(candidate) => attempt.accepted = Some(candidate),
                Err(_) => attempt.failure = Some(Failure::RejectedObservation),
            }
        }
        Err(error) => attempt.failure = Some(Failure::EffectUnknown(error)),
    }
    attempt
}
