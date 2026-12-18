//! Bounded steps that turn observed facts into closed recovery plans.
//!
//! A step reports only what the caller observed. No step proves that a copy
//! exists, that a writer stopped, or that an epoch was published.

/// Separate an observed complete copy from an unobserved or unverified one.
pub(super) fn decide_backup_observation(
    plan: crate::recovery::plans::BackupPlan,
) -> Result<crate::recovery::plans::BackupDecision, crate::recovery::Error> {
    let Some(facts) = plan.integrity else {
        debug_assert!(!plan.is_observed);
        return Ok(crate::recovery::plans::BackupDecision::Plan(plan));
    };
    if !crate::recovery::checks::is_verified_copy(facts) {
        return Ok(crate::recovery::plans::BackupDecision::Refuse(
            crate::recovery::plans::BackupRefusal::UnverifiedCopy,
        ));
    }
    if plan.created_at.is_none() {
        return Ok(crate::recovery::plans::BackupDecision::Refuse(
            crate::recovery::plans::BackupRefusal::MissingCreationObservation,
        ));
    }
    debug_assert!(plan.created_at.is_some());
    Ok(crate::recovery::plans::BackupDecision::Observe(
        crate::recovery::plans::BackupPlan {
            is_observed: true,
            ..plan
        },
    ))
}

/// Admit publication only through a current bound authority observation.
pub(super) fn decide_restore_publication(
    request: &crate::recovery::model::RestoreRequest,
    plan: crate::recovery::plans::RestorePlan,
) -> Result<crate::recovery::plans::RestoreDecision, crate::recovery::Error> {
    let Some(authority) = request.authority else {
        debug_assert!(plan.publication.is_none());
        return Ok(crate::recovery::plans::RestoreDecision::Stage(plan));
    };
    let publication = neural_stream_memory_ir_store_core::store::PublicationRequest {
        epoch: plan.epoch,
        authority_decision_identity: authority.decision_identity,
    };
    debug_assert_eq!(publication.epoch, plan.epoch);
    Ok(crate::recovery::plans::RestoreDecision::Publish(
        crate::recovery::plans::RestorePlan {
            publication: Some(publication),
            ..plan
        },
    ))
}

pub(super) fn replica_view(
    request: &crate::recovery::model::ReplicaRequest,
) -> crate::recovery::plans::ReplicaView {
    crate::recovery::plans::ReplicaView {
        replica_identity: request.replica.replica_identity,
        source_writer: request.replica.source_writer,
        epoch: request.replica.binding.epoch,
        lag_epochs: request.replica.lag.map(|lag| lag.epochs_behind),
        is_write_authorized: false,
    }
}

/// Return the copies whose payload outcome was not observed as requested.
pub(super) fn pending_copies(
    request: &crate::recovery::copies::PropagationRequest,
    now: i64,
) -> alloc::vec::Vec<crate::recovery::plans::CopyRef> {
    named_copies(request, |copy| !is_resolved(request.operation, copy, now))
}

/// Return the copies that reported the requested observed outcome.
pub(super) fn resolved_copies(
    request: &crate::recovery::copies::PropagationRequest,
    now: i64,
) -> alloc::vec::Vec<crate::recovery::plans::CopyRef> {
    named_copies(request, |copy| is_resolved(request.operation, copy, now))
}

/// Name the enumerated copies that `is_selected` admits, in canonical
/// copy-identity order whatever order the caller enumerated them in.
fn named_copies(
    request: &crate::recovery::copies::PropagationRequest,
    is_selected: impl Fn(&crate::recovery::copies::CopyFacts) -> bool,
) -> alloc::vec::Vec<crate::recovery::plans::CopyRef> {
    let mut named: alloc::vec::Vec<crate::recovery::plans::CopyRef> = request
        .copies
        .iter()
        .filter(|copy| is_selected(copy))
        .map(|copy| crate::recovery::plans::CopyRef {
            copy_identity: copy.copy_identity,
            role: copy.role,
        })
        .collect();
    // Copy identities are unique in a validated request, so the order is total.
    named.sort_unstable_by_key(|copy| copy.copy_identity);
    named
}

/// Return whether one copy reported the requested observed outcome.
///
/// The gate compares the request against the observed outcome without an
/// exhaustive match, so a new copy operation extends the enumeration rather
/// than breaking this site. A copy retained under a schedule is resolved only
/// while that schedule outlives `now`: expiry is exclusive.
pub(super) fn is_resolved(
    operation: crate::recovery::copies::CopyOperation,
    copy: &crate::recovery::copies::CopyFacts,
    now: i64,
) -> bool {
    let Some(outcome) = copy.outcome else {
        return false;
    };
    if matches!(operation, crate::recovery::copies::CopyOperation::Purge) {
        return matches!(outcome, crate::recovery::copies::CopyOutcome::Purged);
    }
    if matches!(operation, crate::recovery::copies::CopyOperation::Withdraw) {
        return matches!(outcome, crate::recovery::copies::CopyOutcome::Withdrawn);
    }
    let crate::recovery::copies::CopyOutcome::Retained { retention } = outcome else {
        return false;
    };
    !matches!(
        retention,
        crate::recovery::model::RetentionClass::Scheduled { expires_at } if expires_at <= now
    )
}

/// Return the hold that retains the payload, when one applies.
///
/// A hold reported with the request applies to every operation. A hold an
/// enumerated copy declares, or reports retaining it under in its observed
/// outcome, keeps that copy regardless of any schedule, so it also applies to
/// a purge; the least such hold identity is named, so the result depends
/// neither on the copy order nor on where the hold was found.
pub(super) fn applied_hold(
    request: &crate::recovery::copies::PropagationRequest,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    if request.active_hold.is_some()
        || !matches!(
            request.operation,
            crate::recovery::copies::CopyOperation::Purge
        )
    {
        return request.active_hold;
    }
    request
        .copies
        .iter()
        .flat_map(|copy| {
            let declared = hold_of(copy.retention);
            let reported = reported_retention(copy).and_then(hold_of);
            [declared, reported]
        })
        .flatten()
        .min()
}

/// Return the retention class a copy's observed outcome reports retaining the
/// payload under, when the outcome reports it retained.
fn reported_retention(
    copy: &crate::recovery::copies::CopyFacts,
) -> Option<crate::recovery::model::RetentionClass> {
    let Some(crate::recovery::copies::CopyOutcome::Retained { retention }) = copy.outcome else {
        return None;
    };
    Some(retention)
}

/// Return the hold identity of one retention class, when it is a hold.
fn hold_of(
    retention: crate::recovery::model::RetentionClass,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let crate::recovery::model::RetentionClass::Held { hold_identity } = retention else {
        return None;
    };
    Some(hold_identity)
}

/// Separate a hold that retains every copy from an observed outcome set.
pub(super) fn classify(
    plan: crate::recovery::plans::PropagationPlan,
) -> crate::recovery::plans::PropagationDecision {
    if plan.hold_identity.is_some()
        && matches!(
            plan.operation,
            crate::recovery::copies::CopyOperation::Purge
        )
    {
        return crate::recovery::plans::PropagationDecision::Withhold(alloc::boxed::Box::new(plan));
    }
    if plan.is_complete {
        return crate::recovery::plans::PropagationDecision::Complete(alloc::boxed::Box::new(plan));
    }
    crate::recovery::plans::PropagationDecision::Incomplete(alloc::boxed::Box::new(plan))
}
