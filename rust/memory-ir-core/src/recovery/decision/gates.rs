//! Ordered gates that refuse or stop one recovery operation.
//!
//! Each gate returns the first failing observation and never reads a clock, a
//! store, or an adapter. A gate is a pure function of the supplied facts.

/// Refuse a backup whose retention class is not admissible.
pub(super) fn retention_refusal(
    manifest: &crate::recovery::model::Manifest,
    policy: crate::recovery::model::BackupPolicy,
) -> Option<crate::recovery::plans::BackupRefusal> {
    if matches!(
        manifest.retention,
        crate::recovery::model::RetentionClass::Indefinite
    ) && !policy.permits_indefinite_retention
    {
        return Some(crate::recovery::plans::BackupRefusal::RetentionNotPermitted);
    }
    let crate::recovery::model::RetentionClass::Scheduled { expires_at } = manifest.retention
    else {
        return None;
    };
    let created_at = manifest.created_at?;
    if expires_at <= created_at {
        return Some(crate::recovery::plans::BackupRefusal::RetentionExpired);
    }
    debug_assert!(expires_at > created_at);
    None
}

/// Return the first failing restore gate, when one fails.
pub(super) fn restore_refusal(
    request: &crate::recovery::model::RestoreRequest,
) -> Option<crate::recovery::plans::RestoreRefusal> {
    let staged = request.staged;
    if !staged.is_isolated {
        return Some(crate::recovery::plans::RestoreRefusal::StagingNotIsolated);
    }
    if staged.targets_active_repository {
        return Some(crate::recovery::plans::RestoreRefusal::TargetsActiveRepository);
    }
    if staged.content_identity != request.binding.content_identity {
        return Some(crate::recovery::plans::RestoreRefusal::CanonicalIdentityMismatch);
    }
    if staged.graph_identity != request.binding.graph_identity
        || staged.corruption.missing_edges > 0
    {
        return Some(crate::recovery::plans::RestoreRefusal::GraphClosureMismatch);
    }
    if staged.history_identity != request.binding.history_identity {
        return Some(crate::recovery::plans::RestoreRefusal::HistoryMismatch);
    }
    if staged.policy_identity != request.policy_identity {
        return Some(crate::recovery::plans::RestoreRefusal::PolicyIncompatible);
    }
    if restore_retention_inadmissible(request) {
        return Some(crate::recovery::plans::RestoreRefusal::RetentionInadmissible);
    }
    if !staged.corruption.is_detected() {
        return Some(crate::recovery::plans::RestoreRefusal::CorruptionControlFailed);
    }
    let authority = request.authority?;
    if request.current_time.is_none() {
        return Some(crate::recovery::plans::RestoreRefusal::MissingClock);
    }
    if !crate::recovery::checks::is_current(authority, request.current_time) {
        return Some(crate::recovery::plans::RestoreRefusal::AuthorityExpired);
    }
    if !crate::recovery::checks::is_bound(authority) || !authority.can_publish_restore {
        return Some(crate::recovery::plans::RestoreRefusal::AuthorityDenied);
    }
    debug_assert!(authority.can_publish_restore);
    None
}

/// Return whether the staged retention class is inadmissible at the clock.
pub(super) fn restore_retention_inadmissible(
    request: &crate::recovery::model::RestoreRequest,
) -> bool {
    let crate::recovery::model::RetentionClass::Scheduled { expires_at } = request.staged.retention
    else {
        return false;
    };
    let Some(now) = request.current_time else {
        return false;
    };
    expires_at <= now
}

/// Return why a read cannot be served from this replica observation.
pub(super) fn stale_reason(
    request: &crate::recovery::model::ReplicaRequest,
    policy: crate::recovery::model::BackupPolicy,
) -> Option<crate::recovery::plans::StaleReason> {
    let Some(now) = request.current_time else {
        return Some(crate::recovery::plans::StaleReason::MissingClock);
    };
    if !request.replica.is_read_only {
        return Some(crate::recovery::plans::StaleReason::NotReadOnly);
    }
    let Some(lag) = request.replica.lag else {
        return Some(crate::recovery::plans::StaleReason::MissingLagObservation);
    };
    if lag.observed_at > now {
        return Some(crate::recovery::plans::StaleReason::MissingClock);
    }
    if request.replica.binding.epoch != request.active_epoch {
        return Some(crate::recovery::plans::StaleReason::NotAtActiveEpoch);
    }
    if lag.epochs_behind > policy.max_lag_epochs {
        return Some(crate::recovery::plans::StaleReason::LagExceedsPolicy);
    }
    debug_assert!(lag.epochs_behind <= policy.max_lag_epochs);
    None
}

/// Return the first gate that stops a role transition.
pub(super) fn failover_stop(
    request: &crate::recovery::model::FailoverRequest,
    policy: crate::recovery::model::BackupPolicy,
) -> Option<crate::recovery::plans::FailoverStop> {
    let Some(authority) = request.authority else {
        return Some(crate::recovery::plans::FailoverStop::MissingAuthority);
    };
    if !crate::recovery::checks::is_current(authority, request.current_time) {
        return Some(crate::recovery::plans::FailoverStop::AuthorityStale);
    }
    if !crate::recovery::checks::is_bound(authority) || !authority.can_transition_role {
        return Some(crate::recovery::plans::FailoverStop::AuthorityDenied);
    }
    if let Some(stop) = fencing_stop(request) {
        return Some(stop);
    }
    // The prior writer is fenced so that another writer becomes active; the
    // fenced writer itself is never admitted as the replica to promote.
    let is_fenced_writer = request.replica.replica_identity.content_identity()
        == request.prior_writer.content_identity();
    if request.replica.binding.epoch != request.active_epoch
        || is_fenced_writer
        || !is_lag_admitted(request, policy)
    {
        return Some(crate::recovery::plans::FailoverStop::ReplicaNotAdmitted);
    }
    if !request.replica.is_read_only {
        return Some(crate::recovery::plans::FailoverStop::ReplicaNotReadOnly);
    }
    debug_assert!(request.replica.is_read_only);
    None
}

/// Return whether the replica bound a lag observation that the reviewed policy
/// admits at the decision instant.
///
/// This is the lag half of `stale_reason`: a replica that a read would refuse
/// as stale is never admitted for promotion either.
fn is_lag_admitted(
    request: &crate::recovery::model::FailoverRequest,
    policy: crate::recovery::model::BackupPolicy,
) -> bool {
    let Some(lag) = request.replica.lag else {
        return false;
    };
    request
        .current_time
        .is_some_and(|now| lag.observed_at <= now)
        && lag.epochs_behind <= policy.max_lag_epochs
}

/// Return the fencing gate result for one observed fencing record.
pub(super) fn fencing_stop(
    request: &crate::recovery::model::FailoverRequest,
) -> Option<crate::recovery::plans::FailoverStop> {
    let now = request.current_time?;
    // An observation naming the all-zero absent fencing identity reports no
    // fencing result at all.
    let Some(fencing) = request.fencing.filter(|fencing| {
        !crate::recovery::checks::is_absent(fencing.fencing_identity.content_identity())
    }) else {
        return Some(crate::recovery::plans::FailoverStop::FencingUnknown);
    };
    if fencing.writer != request.prior_writer {
        return Some(crate::recovery::plans::FailoverStop::FencingWriterMismatch);
    }
    if !fencing.is_fenced {
        return Some(crate::recovery::plans::FailoverStop::FencingFailed);
    }
    if fencing.observed_at > now {
        return Some(crate::recovery::plans::FailoverStop::FencingUnknown);
    }
    debug_assert!(fencing.is_fenced);
    debug_assert_eq!(fencing.writer, request.prior_writer);
    None
}
