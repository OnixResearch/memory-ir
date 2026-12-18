//! Canonical request admission before one authorized dispatch.

mod custody;
pub use custody::{AdmissionPort, Admitted, Completion, InputLease, Target};

/// Infrastructure observations returned by this port remain untrusted evidence.
/// The concrete adapter owns source resolution, authority authentication, replay
/// protection and its actual executor call. It must not accept an arbitrary
/// capture from another callback as proof of the authorized invocation.
pub trait ExecutionPort {
    /// Retained outcome, including failures, not automatically a native witness.
    type Observation;

    /// Obtain fresh authenticated input/lowering admission and execution authority.
    /// Do not echo the supplied request or reuse planning/read permission.
    fn current_facts(
        &mut self,
        plan: &neural_stream_memory_ir_core::materialization::training::Plan,
        scope: neural_stream_memory_ir_core::materialization::build::Scope,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::training::execution::Facts,
        crate::materialization::PortFailure,
    >;

    /// Consume one permit, recheck current authority and enforce replay protection
    /// at the dispatch boundary. Own immutable executable/input resolution and
    /// retained output from the actual call. Approved limits are not observed
    /// enforcement. Failure may follow an effect; do not manufacture success.
    fn dispatch(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::training::execution::Permit,
    ) -> Result<Self::Observation, crate::materialization::PortFailure>;
}

/// Phase-specific failure without an invented execution outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Canonical request encoding or binding mismatch before port access.
    Binding,
    /// Current facts could not be obtained. Nothing was dispatched here.
    Admission(crate::materialization::PortFailure),
    /// Deterministic rejection before dispatch.
    Domain(neural_stream_memory_ir_core::materialization::training::execution::Error),
    /// Dispatch failed or its result is unknown. An effect may have occurred.
    Dispatch(crate::materialization::PortFailure),
}

/// Rebind the complete plan, obtain current facts and dispatch at most once.
/// No retry, interpretation, authentication receipt, or promotion occurs here.
// r[impl parametric_memory.execution_admission]
pub fn execute<P: ExecutionPort>(
    port: &mut P,
    plan: neural_stream_memory_ir_core::materialization::training::Plan,
    scope: neural_stream_memory_ir_core::materialization::build::Scope,
) -> Result<P::Observation, Error> {
    let binding = super::project(plan.request())
        .map_err(|_error| Error::Binding)?
        .binding;
    if binding != plan.binding() || scope.training != binding {
        return Err(Error::Binding);
    }
    neural_stream_memory_ir_core::materialization::training::execution::check_scope(&plan, scope)
        .map_err(Error::Domain)?;
    let facts = port.current_facts(&plan, scope).map_err(Error::Admission)?;
    let permit = neural_stream_memory_ir_core::materialization::training::execution::authorize(
        plan, scope, facts,
    )
    .map_err(Error::Domain)?;
    port.dispatch(permit).map_err(Error::Dispatch)
}
