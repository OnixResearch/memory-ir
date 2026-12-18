/// Authenticated host evidence. The shell must not derive it from a request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Witness {
    /// Scope actually bound by the execution evidence.
    pub scope: super::Scope,
    /// All nine native bindings actually covered by the evidence.
    pub build: super::super::training::BuildBinding,
    /// Output interpretation contract covered by the evidence.
    pub outputs: super::super::training::OutputContract,
    /// Exact enforced resource profile, not merely requested limits.
    pub limits: super::super::training::Limits,
    /// Host currently verifies input contents, admission, and native lowering.
    pub inputs_verified: bool,
    /// Owner-validated observation authenticated by this witness.
    pub observation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authenticated receipt for this execution binding, not a planning receipt.
    pub receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Fresh authenticated permission to inspect the exact execution's products.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Authority {
    /// Scope authenticated by the host.
    pub scope: super::Scope,
    /// The training request's external authority profile.
    pub profile: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority decision identity.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Host permits the bounded content read.
    pub allowed: bool,
    /// Time of the authority observation.
    pub observed_at: i64,
    /// Current time supplied by the shell.
    pub now: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
}

/// Current facts from a trusted, injected evidence/authority boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Context {
    /// Missing execution evidence must remain missing.
    pub witness: Option<Witness>,
    /// Fresh authority, separate from content identity.
    pub authority: Authority,
}

pub(crate) fn validate_scope(
    plan: &super::super::training::Plan,
    scope: super::Scope,
) -> Result<(), super::Error> {
    let identities = [
        scope.training,
        scope.invocation,
        scope.executable,
        scope.builder,
        scope.worker,
        scope.store,
    ];
    if scope.training != plan.binding() || !identities.into_iter().all(super::model::present) {
        return Err(super::Error::InvalidScope);
    }
    Ok(())
}

/// Check complete execution bindings and current read authority, without I/O.
// r[impl parametric_memory.reuse]
// r[impl parametric_memory.boundary]
pub fn check_context(
    plan: &super::super::training::Plan,
    scope: super::Scope,
    context: Context,
) -> Result<Witness, super::Error> {
    validate_scope(plan, scope)?;
    let draft = plan.request().bindings();
    let witness = context.witness.ok_or(super::Error::WitnessMismatch)?;
    if witness.scope != scope || witness.build != draft.build {
        return Err(super::Error::WitnessMismatch);
    }
    if witness.outputs != draft.output || witness.limits != draft.limits {
        return Err(super::Error::WitnessMismatch);
    }
    if !witness.inputs_verified
        || !super::model::present(witness.receipt)
        || !super::model::present(witness.observation)
    {
        return Err(super::Error::WitnessMismatch);
    }
    let authority = context.authority;
    if authority.scope != scope || authority.profile != draft.services.authority_scope {
        return Err(super::Error::AuthorityDenied);
    }
    if !authority.allowed || !super::model::present(authority.decision) {
        return Err(super::Error::AuthorityDenied);
    }
    // Planning bounds a read as it bounds execution admission: no authority
    // observed before planning, and the planning decision keeps its expiry.
    let readiness = plan.readiness();
    if authority.observed_at < readiness.current_time
        || authority.observed_at > authority.now
        || authority.now >= authority.valid_until
    {
        return Err(super::Error::AuthorityTime);
    }
    if authority.decision == readiness.authority_decision
        && authority.valid_until != readiness.valid_until
    {
        return Err(super::Error::AuthorityTime);
    }
    debug_assert!(authority.observed_at >= readiness.current_time);
    debug_assert!(!witness.build.network_allowed);
    debug_assert_eq!(witness.scope, authority.scope);
    Ok(witness)
}
