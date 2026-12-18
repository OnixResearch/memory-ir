//! Deterministic retention evaluation over explicit facts only.
//!
//! The evaluation never reads a clock, never infers legal authority, and never
//! reports a planned effect as an observed one.

/// Facts derived once per evaluation. The core reads no clock.
struct Facts {
    now: i64,
    released: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    is_held: bool,
    is_expired: bool,
}

/// Evaluate one retention request using only the supplied facts.
///
/// A missing purpose or missing current time is a refusal, not a clock read.
/// Destructive purge and hold release still require current dedicated
/// authority, and an active hold blocks expiry-based purge.
pub fn decide(
    request: &super::model::Request,
) -> Result<super::plans::Decision, super::issue::Error> {
    super::checks::validate(request)?;
    if request.purpose.is_none() {
        return Ok(super::plans::Decision::Deny(
            super::plans::Denial::MissingPurpose,
        ));
    }
    let Some(now) = request.current_time else {
        return Ok(super::plans::Decision::Deny(
            super::plans::Denial::MissingClock,
        ));
    };
    let mut released: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> =
        alloc::vec::Vec::new();
    if request.release.is_some() {
        if let Some(denial) = super::checks::release_denial(request, now) {
            return Ok(super::plans::Decision::Deny(denial));
        }
        let Some(release) = request.release else {
            return Ok(super::plans::Decision::Deny(
                super::plans::Denial::UnknownHold,
            ));
        };
        released.push(release.hold_identity);
    }
    debug_assert!(request.purpose.is_some());
    debug_assert_eq!(released.len(), usize::from(request.release.is_some()));
    let facts = Facts {
        now,
        is_held: super::checks::has_active_hold(request, &released),
        is_expired: super::checks::is_expired(request, now),
        released,
    };
    Ok(plan_deletion(request, &facts))
}

fn plan_deletion(request: &super::model::Request, facts: &Facts) -> super::plans::Decision {
    debug_assert!(request.policy.max_locations > 0);
    debug_assert!(request.policy.max_holds > 0);
    if facts.is_held {
        return super::plans::Decision::Retain;
    }
    if request.policy.requires_redaction && super::checks::is_secret(request.sensitivity) {
        return super::plans::Decision::Redact(alloc::boxed::Box::new(projection(request)));
    }
    if !facts.is_expired {
        return super::plans::Decision::Retain;
    }
    if request.scope == super::model::Scope::CacheOnly {
        return super::plans::Decision::PurgePlan(alloc::boxed::Box::new(eviction(request, facts)));
    }
    if request.policy.withdraw_on_expiry {
        return super::plans::Decision::Withdraw(alloc::boxed::Box::new(withdrawal(
            request, facts,
        )));
    }
    let authority = match super::checks::purge_authority(request, facts.now) {
        Ok(authority) => authority,
        Err(denial) => return super::plans::Decision::Deny(denial),
    };
    if let Some(pending) = pending_remediation(request) {
        return super::plans::Decision::RemediationRequired(alloc::boxed::Box::new(pending));
    }
    super::plans::Decision::PurgePlan(alloc::boxed::Box::new(purge(
        request,
        facts,
        authority.decision_identity,
    )))
}

fn projection(request: &super::model::Request) -> super::plans::ProjectionPlan {
    debug_assert!(request.policy.requires_redaction);
    debug_assert!(super::checks::is_secret(request.sensitivity));
    super::plans::ProjectionPlan {
        artifact_id: request.artifact_id.clone(),
        source_content_identity: request.content_identity,
        policy_identity: request.policy.policy_identity,
        information_loss: true,
        requires_admission: true,
        tombstone: build_tombstone(request, None),
    }
}

fn withdrawal(request: &super::model::Request, facts: &Facts) -> super::plans::WithdrawalPlan {
    debug_assert!(facts.is_expired);
    debug_assert!(!facts.is_held);
    super::plans::WithdrawalPlan {
        artifact_id: request.artifact_id.clone(),
        next_status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
        released_holds: facts.released.clone(),
    }
}

fn eviction(request: &super::model::Request, facts: &Facts) -> super::plans::PurgePlan {
    let locations: alloc::vec::Vec<super::plans::LocationPlan> = request
        .locations
        .iter()
        .filter(|location| location.class == super::locations::LocationClass::Cache)
        .map(|location| super::plans::LocationPlan {
            class: location.class,
            location_identity: location.location_identity,
            content_identity: location.content_identity,
            action: super::plans::LocationAction::Evict,
            observed: location.observed,
        })
        .collect();
    // A plan may only claim complete inventory when the caller's enumeration was
    // itself known complete and every location it reaches was observed.
    let is_inventory_complete =
        request.inventory_complete && locations.iter().all(|location| location.observed);
    debug_assert!(locations.len() <= request.locations.len());
    debug_assert!(!facts.is_held);
    super::plans::PurgePlan {
        artifact_id: request.artifact_id.clone(),
        content_identity: request.content_identity,
        policy_identity: request.policy.policy_identity,
        authority_decision: None,
        state: super::locations::DeletionState::Evicted,
        dependents: alloc::vec::Vec::new(),
        approved_dependents: alloc::vec::Vec::new(),
        locations,
        derivatives: alloc::vec::Vec::new(),
        released_holds: facts.released.clone(),
        tombstone: None,
        is_inventory_complete,
    }
}

fn purge(
    request: &super::model::Request,
    facts: &Facts,
    authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> super::plans::PurgePlan {
    let locations: alloc::vec::Vec<super::plans::LocationPlan> = request
        .locations
        .iter()
        .map(|location| super::plans::LocationPlan {
            class: location.class,
            location_identity: location.location_identity,
            content_identity: location.content_identity,
            action: super::plans::LocationAction::Purge,
            observed: location.observed,
        })
        .collect();
    let is_inventory_complete = super::checks::inventory_complete(request);
    debug_assert!(locations.len() <= request.locations.len());
    debug_assert!(facts.is_expired);
    super::plans::PurgePlan {
        artifact_id: request.artifact_id.clone(),
        content_identity: request.content_identity,
        policy_identity: request.policy.policy_identity,
        authority_decision: Some(authority_decision),
        state: super::locations::DeletionState::Purged,
        dependents: alloc::vec::Vec::new(),
        approved_dependents: approved_dependents(request),
        locations,
        derivatives: derivative_plans(request),
        released_holds: facts.released.clone(),
        tombstone: Some(build_tombstone(request, Some(authority_decision))),
        is_inventory_complete,
    }
}

/// Dependents a purge runs past: a purge is planned only once no dependent
/// blocks it, so every approved-unresolved dependent here was admitted by a
/// policy that allows unresolved remediation. They are sorted by artifact
/// identity, which a request names at most once.
fn approved_dependents(
    request: &super::model::Request,
) -> alloc::vec::Vec<super::plans::ApprovedDependent> {
    debug_assert!(request.dependents.iter().all(|dependent| {
        !super::checks::is_dependent_blocking(
            dependent.state,
            request.policy.allows_unresolved_remediation,
        )
    }));
    let mut approved: alloc::vec::Vec<_> = request
        .dependents
        .iter()
        .filter_map(|dependent| match dependent.state {
            super::locations::DependentState::ApprovedUnresolved { approval } => {
                Some(super::plans::ApprovedDependent {
                    artifact_id: dependent.artifact_id.clone(),
                    approval,
                })
            }
            super::locations::DependentState::Invalidated
            | super::locations::DependentState::Pending => None,
        })
        .collect();
    approved.sort_by(|left, right| left.artifact_id.cmp(&right.artifact_id));
    approved
}

fn derivative_plans(
    request: &super::model::Request,
) -> alloc::vec::Vec<super::plans::DerivativePlan> {
    request
        .derivatives
        .iter()
        .map(|derivative| super::plans::DerivativePlan {
            derivative_identity: derivative.derivative_identity,
            disposition: derivative_disposition(derivative.state),
        })
        .collect()
}

fn derivative_disposition(
    state: super::locations::DerivativeState,
) -> super::plans::DerivativeDisposition {
    if let super::locations::DerivativeState::Rebuilt { rebuild_identity } = state {
        return super::plans::DerivativeDisposition::Rebuilt { rebuild_identity };
    }
    if matches!(state, super::locations::DerivativeState::RoutingActive) {
        return super::plans::DerivativeDisposition::RoutingUnresolved;
    }
    super::plans::DerivativeDisposition::RoutingDisabledOnly
}

fn pending_remediation(
    request: &super::model::Request,
) -> Option<super::plans::PendingRemediation> {
    let can_proceed_unresolved = request.policy.allows_unresolved_remediation;
    let dependents: alloc::vec::Vec<super::plans::DependentAction> = request
        .dependents
        .iter()
        .filter(|dependent| {
            super::checks::is_dependent_blocking(dependent.state, can_proceed_unresolved)
        })
        .map(|dependent| super::plans::DependentAction {
            artifact_id: dependent.artifact_id.clone(),
            action: crate::materialization::RemediationAction::DisableAdapter,
        })
        .collect();
    let derivatives: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> =
        request
            .derivatives
            .iter()
            .filter(|derivative| {
                super::checks::is_derivative_blocking(derivative.state, can_proceed_unresolved)
            })
            .map(|derivative| derivative.derivative_identity)
            .collect();
    if dependents.is_empty() && derivatives.is_empty() {
        return None;
    }
    debug_assert!(dependents.len() <= request.dependents.len());
    debug_assert!(derivatives.len() <= request.derivatives.len());
    Some(super::plans::PendingRemediation {
        artifact_id: request.artifact_id.clone(),
        dependents,
        derivatives,
    })
}

fn build_tombstone(
    request: &super::model::Request,
    authority: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> super::locations::Tombstone {
    super::locations::Tombstone {
        artifact_id: request.artifact_id.clone(),
        content_identity: request.content_identity,
        policy_identity: request.policy.policy_identity,
        authority_decision: authority,
        lineage_identity: request.lineage_identity,
    }
}
