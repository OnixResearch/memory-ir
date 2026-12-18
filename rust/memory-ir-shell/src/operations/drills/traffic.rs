//! Service traffic joins and canary-gated traffic expansion.

// r[impl memory_operations.identity]
/// Admit every running service's reported identities against the deployment.
#[must_use]
pub fn join_all(
    root: &super::super::Root,
    joins: &[neural_stream_memory_ir_core::operations::Join],
) -> Vec<
    Result<
        neural_stream_memory_ir_core::operations::Service,
        neural_stream_memory_ir_core::operations::Mismatch,
    >,
> {
    joins
        .iter()
        .map(|join| {
            neural_stream_memory_ir_core::operations::admit_traffic(root.deployment(), join)
        })
        .collect()
}

/// One candidate release and the readiness facts observed for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// Candidate release.
    pub release: neural_stream_memory_ir_core::operations::Release,
    /// Frozen canary cohort.
    pub frozen_cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Rollback target.
    pub predecessor: neural_stream_memory_ir_core::operations::Predecessor,
    /// Whether current authority was observed.
    pub is_authority_current: bool,
    /// Whether recovery readiness was observed.
    pub is_recovery_ready: bool,
}

/// Observed traffic-expansion result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Expanded {
    /// Core decision.
    pub decision: Result<
        neural_stream_memory_ir_core::operations::Traffic,
        neural_stream_memory_ir_core::operations::TrafficDenial,
    >,
    /// Observed canary facts.
    pub canary: neural_stream_memory_ir_core::operations::Canary,
    /// Observed routes after the decision was applied.
    pub routes: neural_stream_memory_ir_core::operations::Routes,
}

// r[impl memory_operations.rollout]
/// Observe the canary, decide in the core, and apply only the decided routes.
///
/// An admitted release becomes the active route; a denied release has its
/// canary route disabled while the active release stays unchanged.
///
/// # Errors
///
/// Returns a rollout-port failure.
pub fn expand(
    root: &mut super::super::Root,
    candidate: &Candidate,
) -> Result<Expanded, super::super::Error> {
    let port = &mut root.adapters.switchboard;
    let canary = super::super::interfaces::RolloutPort::canary(port, candidate.release.identity)
        .map_err(super::super::Error::Port)?;
    let expansion = neural_stream_memory_ir_core::operations::Expansion {
        release: candidate.release,
        frozen_cohort: candidate.frozen_cohort,
        canary: canary.clone(),
        predecessor: candidate.predecessor,
        is_authority_current: candidate.is_authority_current,
        is_recovery_ready: candidate.is_recovery_ready,
    };
    let decision = neural_stream_memory_ir_core::operations::select_traffic(&expansion);
    let current = port.routes;
    let next = decision.map_or_else(
        |_denial| neural_stream_memory_ir_core::operations::disable_route(current),
        |traffic| neural_stream_memory_ir_core::operations::Routes {
            active: traffic.release,
            canary: None,
            is_serving: true,
        },
    );
    let routes = super::super::interfaces::RolloutPort::apply_routes(port, next)
        .map_err(super::super::Error::Port)?;
    debug_assert_eq!(routes, next);
    debug_assert!(routes.canary.is_none());
    Ok(Expanded {
        decision,
        canary,
        routes,
    })
}
