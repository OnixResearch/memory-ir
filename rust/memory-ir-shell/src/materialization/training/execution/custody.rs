/// Invocation plus the opaque byte identity of its complete configured context.
/// The admission service must resolve this identity independently, not trust it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    /// Requested execution scope, not an execution observation.
    pub scope: neural_stream_memory_ir_core::materialization::build::Scope,
    /// BLAKE3 of the retained context record, not a credential or fresh identity.
    pub descriptor: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Authenticated service response bound to the complete requested context.
/// These ordinary values are not authentication of arbitrary callbacks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Admitted {
    /// Independently authenticated context target.
    pub target: Target,
    /// Current policy inputs from that same admission.
    pub facts: neural_stream_memory_ir_core::materialization::training::execution::Facts,
}

/// Mechanical disposition for resource custody, not native build success.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Completion {
    /// The adapter did not call the executor.
    NotStarted,
    /// The owner returned captured output after its owned teardown.
    Captured,
    /// Complete execution/teardown facts are unavailable.
    Uncertain,
}

/// Owned custody of admitted inputs and the actual enforcement context.
/// Implementations must retain protection through execution. Uncertain completion,
/// finalization failure, or drop without completion must quarantine custody until
/// independently resolved; they must not silently release active resources.
pub trait InputLease {
    /// Fresh independently authenticated facts, including all requested limits.
    /// Approved limits remain distinct from observed enforcement evidence.
    fn admission(&self) -> Admitted;

    /// Recheck current authority and record disposition before safe release.
    /// Captured does not mean successful training. Own finite timeouts and
    /// cancellation; failures must preserve custody and replay state.
    fn complete(
        &mut self,
        completion: Completion,
    ) -> Result<(), crate::materialization::PortFailure>;
}

/// Trusted admission, immutable custody, enforcement and durable replay boundary.
/// No production implementation is selected by this contract. Model output,
/// expected references, or matching context hashes do not authenticate facts.
pub trait AdmissionPort {
    /// Owned guard that keeps the admitted context protected during the call.
    type Lease: InputLease;

    /// Independently resolve and check the complete request/context, including
    /// executable/search-path closure, inputs, services, budgets and authority.
    /// This operation must not dispatch the requested native job.
    fn current(
        &mut self,
        plan: &neural_stream_memory_ir_core::materialization::training::Plan,
        target: Target,
    ) -> Result<Admitted, crate::materialization::PortFailure>;

    /// Recheck authority, reserve the invocation against global replay, and hold
    /// immutable inputs plus actual enforcement before returning fresh facts.
    /// No requested job may start before the caller validates those facts.
    fn acquire(
        &mut self,
        permit: &neural_stream_memory_ir_core::materialization::training::execution::Permit,
        target: Target,
    ) -> Result<Self::Lease, crate::materialization::PortFailure>;
}
