//! Canary traffic admission, verified-predecessor rollback, and route state.

/// Kind of immutable release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleaseKind {
    /// Service binary.
    Binary,
    /// Reviewed policy.
    Policy,
    /// Payload schema.
    Schema,
    /// Model or evaluator weights.
    Model,
    /// Adapter contract.
    Adapter,
}

/// One immutable release and the predecessor it replaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Release {
    /// Release kind.
    pub kind: ReleaseKind,
    /// Immutable release identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Currently active release this one replaces.
    pub predecessor: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Frozen canary gate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Gate {
    /// Protected-effect authority controls.
    Authority,
    /// Memory correctness controls.
    Correctness,
    /// Recovery readiness controls.
    Recovery,
    /// Credential-redaction controls.
    Redaction,
    /// Latency threshold.
    Latency,
}

/// Every frozen canary gate. Each must pass; none trades against throughput.
pub const GATES: [Gate; 5] = [
    Gate::Authority,
    Gate::Correctness,
    Gate::Recovery,
    Gate::Redaction,
    Gate::Latency,
];

/// One observed canary gate result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateResult {
    /// Gate.
    pub gate: Gate,
    /// Whether the canary cohort passed the gate.
    pub is_passed: bool,
}

/// Observed canary facts for one release.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Canary {
    /// Release the canary ran.
    pub release: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Cohort the canary ran on.
    pub cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed gate results.
    pub results: alloc::vec::Vec<GateResult>,
    /// Observed throughput change. Reported only; it never admits traffic.
    pub throughput_delta_ppm: i64,
}

/// Rollback target facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Predecessor {
    /// Predecessor release identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the predecessor was verified restorable under current gates.
    pub is_verified: bool,
}

/// Every fact broad traffic admission needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Expansion {
    /// Candidate release.
    pub release: Release,
    /// Frozen canary cohort.
    pub frozen_cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed canary facts.
    pub canary: Canary,
    /// Rollback target.
    pub predecessor: Predecessor,
    /// Whether current authority for the release was observed.
    pub is_authority_current: bool,
    /// Whether recovery readiness was observed.
    pub is_recovery_ready: bool,
}

/// Broad traffic admitted for one release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Traffic {
    /// Admitted release.
    pub release: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Verified rollback target retained with the admission.
    pub predecessor: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Traffic-expansion denial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrafficDenial {
    /// The release or its predecessor identity is unbound.
    UnboundRelease,
    /// The canary ran a different release.
    ReleaseMismatch,
    /// The canary ran outside the frozen cohort, or no cohort was frozen.
    CohortMismatch,
    /// A frozen gate has no observed result.
    GateMissing(Gate),
    /// A frozen gate failed.
    GateFailed(Gate),
    /// The rollback predecessor is not the replaced release, is the release
    /// itself, or is unverified.
    PredecessorUnverified,
    /// Current authority was not observed.
    AuthorityNotCurrent,
    /// Recovery readiness was not observed.
    RecoveryNotReady,
}

// r[impl memory_operations.rollout]
/// Admit broad traffic only after every frozen gate and readiness fact.
///
/// Throughput is never an input to the decision.
///
/// # Errors
///
/// Returns the first identity, cohort, gate, predecessor, authority, or
/// recovery denial.
pub fn select_traffic(expansion: &Expansion) -> Result<Traffic, TrafficDenial> {
    let release = expansion.release;
    if super::is_unbound(release.identity) || super::is_unbound(release.predecessor) {
        return Err(TrafficDenial::UnboundRelease);
    }
    if expansion.canary.release != release.identity {
        return Err(TrafficDenial::ReleaseMismatch);
    }
    if expansion.canary.cohort != expansion.frozen_cohort
        || super::is_unbound(expansion.frozen_cohort)
    {
        return Err(TrafficDenial::CohortMismatch);
    }
    let gates = GATES;
    debug_assert_eq!(gates.len(), 5);
    for gate in gates {
        let mut observed = expansion
            .canary
            .results
            .iter()
            .filter(|row| row.gate == gate);
        let first = observed.next().ok_or(TrafficDenial::GateMissing(gate))?;
        if !first.is_passed || observed.any(|row| !row.is_passed) {
            return Err(TrafficDenial::GateFailed(gate));
        }
    }
    let predecessor = expansion.predecessor;
    if predecessor.identity != release.predecessor
        || predecessor.identity == release.identity
        || !predecessor.is_verified
    {
        return Err(TrafficDenial::PredecessorUnverified);
    }
    if !expansion.is_authority_current {
        return Err(TrafficDenial::AuthorityNotCurrent);
    }
    if !expansion.is_recovery_ready {
        return Err(TrafficDenial::RecoveryNotReady);
    }
    debug_assert_ne!(release.identity, predecessor.identity);
    Ok(Traffic {
        release: release.identity,
        predecessor: predecessor.identity,
    })
}

/// Observed route state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Routes {
    /// Last observed active release.
    pub active: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Canary release receiving cohort traffic, when one does.
    pub canary: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Whether the active route serves traffic.
    pub is_serving: bool,
}

/// Return route state with canary traffic disabled; the active release stays.
#[must_use]
pub const fn disable_route(routes: Routes) -> Routes {
    Routes {
        active: routes.active,
        canary: None,
        is_serving: routes.is_serving,
    }
}

/// Every fact a rollback needs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rollback {
    /// Current observed routes.
    pub routes: Routes,
    /// Active release, which names its predecessor.
    pub active: Release,
    /// Rollback target.
    pub predecessor: Predecessor,
    /// Whether current rollback authority was observed.
    pub is_authority_current: bool,
}

/// Admitted rollback plan. A plan claims nothing until a switch is observed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RollbackPlan {
    /// Release being replaced.
    pub from: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Verified predecessor to activate.
    pub to: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Rollback denial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RollbackDenial {
    /// The active release or its recorded predecessor identity is unbound.
    UnboundRelease,
    /// The observed active route is not the release being rolled back.
    ActiveMismatch,
    /// The target is not the active release's recorded predecessor, or is the
    /// active release itself.
    PredecessorMismatch,
    /// The predecessor was not verified.
    PredecessorUnverified,
    /// Current rollback authority was not observed.
    AuthorityNotCurrent,
}

/// Admit rollback to the active release's verified predecessor.
///
/// # Errors
///
/// Returns the first identity, route, predecessor, or authority denial.
pub fn plan_rollback(rollback: &Rollback) -> Result<RollbackPlan, RollbackDenial> {
    if super::is_unbound(rollback.active.identity) || super::is_unbound(rollback.active.predecessor)
    {
        return Err(RollbackDenial::UnboundRelease);
    }
    if rollback.routes.active != rollback.active.identity {
        return Err(RollbackDenial::ActiveMismatch);
    }
    if rollback.predecessor.identity != rollback.active.predecessor
        || rollback.predecessor.identity == rollback.active.identity
    {
        return Err(RollbackDenial::PredecessorMismatch);
    }
    if !rollback.predecessor.is_verified {
        return Err(RollbackDenial::PredecessorUnverified);
    }
    if !rollback.is_authority_current {
        return Err(RollbackDenial::AuthorityNotCurrent);
    }
    Ok(RollbackPlan {
        from: rollback.active.identity,
        to: rollback.predecessor.identity,
    })
}

/// Settle a rollback plan against the observed active-pointer switch.
///
/// Only an observed switch to the planned, bound predecessor, distinct from
/// the release it replaces, completes the rollback. Otherwise serving stops on
/// the last observed active release; the result never claims the predecessor
/// is active or that outside effects reversed.
#[must_use]
pub fn settle_rollback(
    plan: RollbackPlan,
    observed: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Routes {
    if observed == Some(plan.to) && !super::is_unbound(plan.to) && plan.to != plan.from {
        return Routes {
            active: plan.to,
            canary: None,
            is_serving: true,
        };
    }
    Routes {
        active: plan.from,
        canary: None,
        is_serving: false,
    }
}
