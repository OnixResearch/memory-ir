//! Operator incident-action admission and observed-execution settlement.

/// Incident action class.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Action {
    /// Quarantine inbound evidence.
    Quarantine,
    /// Fence the repository writer.
    FenceWriter,
    /// Disable one traffic route.
    DisableRoute,
    /// Revoke one externally custodied key.
    RevokeKey,
    /// Restore from a verified backup.
    Restore,
    /// Roll back to a verified predecessor.
    Rollback,
    /// Export bounded incident evidence.
    ExportEvidence,
}

/// Every incident action, in canonical order.
pub const ACTIONS: [Action; 7] = [
    Action::Quarantine,
    Action::FenceWriter,
    Action::DisableRoute,
    Action::RevokeKey,
    Action::Restore,
    Action::Rollback,
    Action::ExportEvidence,
];

/// Operator role.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Role {
    /// First responder.
    Responder,
    /// Release manager.
    ReleaseManager,
    /// External key custodian liaison.
    KeyCustodian,
    /// Recovery operator.
    RecoveryOperator,
}

/// One reviewed capability: an operator in a role may take an action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capability {
    /// Operator identity.
    pub operator: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Role the operator acts in.
    pub role: Role,
    /// Permitted action.
    pub action: Action,
}

/// One requested incident action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionRequest {
    /// Requested action.
    pub action: Action,
    /// Subject the action acts on.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authenticated operator identity.
    pub operator: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Claimed role.
    pub role: Role,
    /// Reviewed reason identity.
    pub reason: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Retry-coalescing identity.
    pub idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority epoch the operator observed.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Reviewed capabilities, current authority, and previously admitted requests.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Roster {
    /// Reviewed operator capabilities.
    pub capabilities: alloc::vec::Vec<Capability>,
    /// Current authority epoch.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Previously admitted requests.
    pub admitted: alloc::vec::Vec<ActionRequest>,
}

/// Incident-action denial. A denied action changes nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionDenial {
    /// No reason identity was supplied.
    MissingReason,
    /// No idempotency identity was supplied.
    MissingIdempotency,
    /// No subject identity was supplied.
    MissingSubject,
    /// No operator identity was supplied.
    MissingOperator,
    /// The operator observed a superseded authority epoch.
    StaleAuthority,
    /// The operator holds no capability for this action in this role.
    MissingCapability,
    /// The idempotency identity was reused for a different request, wherever
    /// that request appears among the admitted ones.
    ConflictingRetry,
}

/// Admitted incident plan. A plan is not an executed effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionPlan {
    /// Admitted request.
    pub request: ActionRequest,
    /// Whether an identical request was already admitted.
    pub is_replay: bool,
}

/// Observed adapter execution of one plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Execution {
    /// Idempotency identity the adapter executed.
    pub idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the adapter observed the effect succeed.
    pub is_succeeded: bool,
}

/// Settled standing of one plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// No bound execution was observed; the action remains a plan.
    Planned,
    /// Execution was observed to succeed.
    Executed,
    /// Execution was observed to fail.
    Failed,
}

// r[impl memory_operations.incidents]
/// Admit one incident action under role, reason, idempotency, and current
/// authority.
///
/// # Errors
///
/// Returns the first reason, idempotency, subject, operator, authority,
/// capability, or retry denial.
pub fn admit_action(roster: &Roster, request: &ActionRequest) -> Result<ActionPlan, ActionDenial> {
    if super::is_unbound(request.reason) {
        return Err(ActionDenial::MissingReason);
    }
    if super::is_unbound(request.idempotency) {
        return Err(ActionDenial::MissingIdempotency);
    }
    if super::is_unbound(request.subject) {
        return Err(ActionDenial::MissingSubject);
    }
    if super::is_unbound(request.operator) {
        return Err(ActionDenial::MissingOperator);
    }
    if request.authority_epoch != roster.authority_epoch
        || super::is_unbound(roster.authority_epoch)
    {
        return Err(ActionDenial::StaleAuthority);
    }
    let capability = Capability {
        operator: request.operator,
        role: request.role,
        action: request.action,
    };
    if !roster.capabilities.contains(&capability) {
        return Err(ActionDenial::MissingCapability);
    }
    // Every admitted request under this key must be this request; a retry is
    // decided by the whole history, not by whichever row comes first.
    let mut prior = roster
        .admitted
        .iter()
        .filter(|row| row.idempotency == request.idempotency);
    let is_replay = prior.clone().next().is_some();
    if prior.any(|row| row != request) {
        return Err(ActionDenial::ConflictingRetry);
    }
    debug_assert!(!super::is_unbound(request.authority_epoch));
    Ok(ActionPlan {
        request: *request,
        is_replay,
    })
}

/// Settle one plan against an observed adapter execution.
///
/// Absent or unbound execution leaves the action a plan.
#[must_use]
pub fn settle(plan: &ActionPlan, observed: Option<Execution>) -> Standing {
    let Some(execution) = observed else {
        return Standing::Planned;
    };
    if super::is_unbound(execution.idempotency) || execution.idempotency != plan.request.idempotency
    {
        return Standing::Planned;
    }
    if execution.is_succeeded {
        Standing::Executed
    } else {
        Standing::Failed
    }
}
