//! Execution admission is separate from planning and product-read authority.

/// Authenticated purpose of a current grant, not a model-selected operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Purpose {
    /// Permission to prepare a plan only.
    Plan,
    /// Permission to inspect existing products only.
    Inspect,
    /// Permission to dispatch this exact native request.
    Execute,
    /// An unsupported or absent purpose.
    Unknown,
}

/// Current facts from the application's trusted admission/authority boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Facts {
    /// Exact request, invocation, executable, builder, worker and store.
    pub scope: super::super::build::Scope,
    /// Independently admitted input and lowering bindings, never echoed claims.
    pub build: super::BuildBinding,
    /// Admitted output interpretation contract.
    pub outputs: super::OutputContract,
    /// Explicitly approved limits, NOT observed enforcement.
    pub approved_limits: super::Limits,
    /// Whether input contents, source admission and lowering are current.
    pub inputs_verified: bool,
    /// Authenticated operation purpose.
    pub purpose: Purpose,
    /// Authenticated external authority profile.
    pub profile: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority decision, not a planning receipt.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current permission to dispatch this exact request.
    pub allowed: bool,
    /// Time of the fresh observation.
    pub observed_at: i64,
    /// Current time obtained outside the core.
    pub now: i64,
    /// Exclusive grant expiry.
    pub valid_until: i64,
}

/// A rejection before execution. No outcome or receipt is invented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Invalid or mismatched execution scope.
    Scope(super::super::build::Error),
    /// Current source/lowering admission does not cover this plan.
    Inputs,
    /// Current schema or approved limits differ from this request.
    Contract,
    /// The grant is absent, denied, or for another operation/profile.
    Authority,
    /// The grant is stale, future-dated, expired, or older than planning.
    Time,
}

/// Affine dispatch permission, not an execution observation or replay ledger.
///
/// The effect adapter must recheck current authority and prevent invocation replay.
/// Calling admission twice does not establish that two executions are allowed.
///
/// ```compile_fail
/// fn duplicate(p: neural_stream_memory_ir_core::materialization::training::execution::Permit) {
///     let _copy = p.clone();
/// }
/// ```
#[derive(Debug)]
pub struct Permit {
    plan: super::Plan,
    facts: Facts,
}

impl Permit {
    /// Immutable complete request owned by this dispatch.
    #[must_use]
    pub const fn plan(&self) -> &super::Plan {
        &self.plan
    }

    /// Admission-time facts. These do not attest later execution or enforcement.
    #[must_use]
    pub const fn facts(&self) -> Facts {
        self.facts
    }
}

/// Check an execution scope without obtaining facts or granting authority.
pub fn check_scope(plan: &super::Plan, scope: super::super::build::Scope) -> Result<(), Error> {
    super::super::build::host::validate_scope(plan, scope).map_err(Error::Scope)
}

/// Admit only fresh execution-purpose authority and independently current inputs.
/// This pure policy does not authenticate supplied facts; the adapter must do so.
// r[impl parametric_memory.execution_admission]
pub fn authorize(
    plan: super::Plan,
    scope: super::super::build::Scope,
    facts: Facts,
) -> Result<Permit, Error> {
    check_scope(&plan, scope)?;
    if facts.scope != scope
        || !facts.inputs_verified
        || facts.build != plan.request().bindings().build
    {
        return Err(Error::Inputs);
    }
    let draft = plan.request().bindings();
    if facts.outputs != draft.output || facts.approved_limits != draft.limits {
        return Err(Error::Contract);
    }
    if facts.purpose != Purpose::Execute || !facts.allowed {
        return Err(Error::Authority);
    }
    if facts.profile != draft.services.authority_scope || facts.decision.digest_bytes() == [0; 32] {
        return Err(Error::Authority);
    }
    if facts.observed_at < plan.readiness().current_time
        || facts.observed_at > facts.now
        || facts.now >= facts.valid_until
    {
        return Err(Error::Time);
    }
    if facts.decision == plan.readiness().authority_decision
        && facts.valid_until != plan.readiness().valid_until
    {
        return Err(Error::Time);
    }
    debug_assert_eq!(facts.scope.training, plan.binding());
    debug_assert!(!facts.build.network_allowed);
    Ok(Permit { plan, facts })
}

/// Recheck leased facts at dispatch without reusing an older authorization view.
/// This consumes the previous permit. Authentication and replay remain external.
// r[impl parametric_memory.execution_admission]
pub fn refresh(permit: Permit, facts: Facts) -> Result<Permit, Error> {
    if facts.observed_at < permit.facts.now {
        return Err(Error::Time);
    }
    if facts.decision == permit.facts.decision && facts.valid_until != permit.facts.valid_until {
        return Err(Error::Time);
    }
    authorize(permit.plan, permit.facts.scope, facts)
}
