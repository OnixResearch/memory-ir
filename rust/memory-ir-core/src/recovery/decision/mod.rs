//! Deterministic recovery decisions over explicit caller facts.
//!
//! No function here reads a clock, opens a store, contacts an adapter, fenced a
//! writer, or published an epoch. Each returns a decision or a plan for an
//! authorized shell.

mod gates;
mod steps;

/// Decide one backup attempt without creating any copy.
///
/// A request with no adapter completion observation returns a plan for the
/// adapter and never a durable-copy decision. An all-zero backup, repository,
/// adapter, or hold identity is rejected as absent, and an all-zero key
/// identity is refused as a missing key.
pub fn decide_backup(
    manifest: &super::model::Manifest,
    policy: super::model::BackupPolicy,
) -> Result<super::plans::BackupDecision, super::Error> {
    super::checks::validate_policy(policy)?;
    super::checks::validate_binding(&manifest.binding)?;
    super::checks::validate_manifest(manifest)?;
    if manifest.policy_identity != policy.policy_identity {
        return Err(super::Error::PolicyMismatch);
    }
    // The all-zero digest is the absent identity, so it names no observed key.
    let Some(key_identity) = manifest
        .key_identity
        .filter(|key| !super::checks::is_absent(key.content_identity()))
    else {
        return Ok(super::plans::BackupDecision::Refuse(
            super::plans::BackupRefusal::MissingKeyIdentity,
        ));
    };
    if let Some(refusal) = gates::retention_refusal(manifest, policy) {
        return Ok(super::plans::BackupDecision::Refuse(refusal));
    }
    let plan = super::plans::BackupPlan {
        backup_identity: manifest.backup_identity,
        repository_identity: manifest.repository_identity,
        binding: manifest.binding,
        policy_identity: manifest.policy_identity,
        adapter_identity: manifest.adapter_identity,
        key_identity,
        retention: manifest.retention,
        created_at: manifest.created_at,
        integrity: manifest.integrity,
        is_observed: false,
    };
    // A planned copy binds the exact manifest it was derived from and never
    // claims observation before the adapter reports one.
    debug_assert_eq!(plan.binding, manifest.binding);
    debug_assert_eq!(plan.adapter_identity, manifest.adapter_identity);
    debug_assert!(!plan.is_observed);
    steps::decide_backup_observation(plan)
}

/// Reject a restore request on its own facts, before any copy is staged.
///
/// These are the rejections [`decide_restore`] makes first, none of which
/// reads a staged fact: an epoch binding that names an absent identity,
/// repeats one, or names its own parent; an all-zero restore or backup
/// identity; an all-zero policy identity; and an authority window that runs
/// backward. A shell runs this check before staging, so a request it rejects
/// stages nothing.
pub fn check_restore_request(
    restore_identity: super::identities::RestoreIdentity,
    backup_identity: super::identities::BackupIdentity,
    binding: &super::model::EpochBinding,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    authority: Option<super::model::AuthorityFacts>,
) -> Result<(), super::Error> {
    super::checks::validate_binding(binding)?;
    super::checks::validate_restore_identities(restore_identity, backup_identity, policy_identity)?;
    if let Some(authority) = authority {
        super::checks::validate_authority(authority)?;
    }
    Ok(())
}

/// Decide one restore admission and active-publication plan.
///
/// Every gate must pass before active publication is even planned, and the
/// staged copy is never the active repository. The request is first checked
/// by [`check_restore_request`]; an all-zero staged hold identity is then
/// rejected as absent.
pub fn decide_restore(
    request: &super::model::RestoreRequest,
    observation: super::plans::RestoreObservation,
) -> Result<super::plans::RestoreDecision, super::Error> {
    check_restore_request(
        request.restore_identity,
        request.backup_identity,
        &request.binding,
        request.policy_identity,
        request.authority,
    )?;
    super::checks::require_hold(request.staged.retention, "staged.retention")?;
    if let Some(refusal) = gates::restore_refusal(request) {
        return Ok(super::plans::RestoreDecision::Refuse(refusal));
    }
    let metrics = super::plans::measure(observation.point, observation.clock)?;
    // The measurement derives from the supplied observation alone.
    debug_assert_eq!(metrics.restored_epoch, observation.point.restored_to.epoch);
    debug_assert!(metrics.recovery_time_seconds.is_none_or(|value| value >= 0));
    if metrics.restored_epoch != request.binding.epoch {
        return Ok(super::plans::RestoreDecision::Refuse(
            super::plans::RestoreRefusal::CanonicalIdentityMismatch,
        ));
    }
    let plan = super::plans::RestorePlan {
        restore_identity: request.restore_identity,
        backup_identity: request.backup_identity,
        epoch: request.binding.epoch,
        policy_identity: request.policy_identity,
        metrics,
        publication: None,
    };
    steps::decide_restore_publication(request, plan)
}

/// Decide whether one replica may serve, and never whether it may write.
///
/// An all-zero replica or source-writer identity is rejected as absent before
/// any read or write is decided.
pub fn decide_replica(
    request: &super::model::ReplicaRequest,
    policy: super::model::BackupPolicy,
) -> Result<super::plans::ReplicaDecision, super::Error> {
    super::checks::validate_policy(policy)?;
    super::checks::validate_binding(&request.replica.binding)?;
    super::checks::validate_replica(&request.replica)?;
    let view = steps::replica_view(request);
    if matches!(
        request.operation,
        super::model::ReplicaOperation::Transaction
    ) {
        return Ok(super::plans::ReplicaDecision::DenyWrite(view));
    }
    if let Some(reason) = gates::stale_reason(request, policy) {
        return Ok(super::plans::ReplicaDecision::DenyStale(view, reason));
    }
    debug_assert!(!view.is_write_authorized);
    Ok(super::plans::ReplicaDecision::Serve(view))
}

/// Decide one role transition that stops unless fencing was observed.
///
/// A request that names an all-zero prior-writer, replica, source-writer,
/// idempotency or request identity, a replica epoch binding or a retained
/// prior transition with an all-zero identity, another reviewed policy than
/// the one supplied, or an authority window that runs backward is rejected
/// before any prior transition is replayed. An all-zero fencing identity is
/// no fencing result and stops as `FailoverStop::FencingUnknown`.
pub fn decide_failover(
    request: &super::model::FailoverRequest,
    policy: super::model::BackupPolicy,
) -> Result<super::plans::FailoverDecision, super::Error> {
    super::checks::validate_policy(policy)?;
    super::checks::validate_binding(&request.replica.binding)?;
    super::checks::validate_failover(request)?;
    if request.policy_identity != policy.policy_identity {
        return Err(super::Error::PolicyMismatch);
    }
    if let Some(authority) = request.authority {
        super::checks::validate_authority(authority)?;
    }
    if let Some(prior) = request.prior {
        if prior.idempotency_identity == request.idempotency_identity {
            if prior.request_identity == request.request_identity {
                return Ok(super::plans::FailoverDecision::Replay(prior));
            }
            return Err(super::Error::TransitionIdentityConflict);
        }
    }
    if let Some(stop) = gates::failover_stop(request, policy) {
        return Ok(super::plans::FailoverDecision::Stop(stop));
    }
    let Some(authority) = request.authority else {
        return Ok(super::plans::FailoverDecision::Stop(
            super::plans::FailoverStop::MissingAuthority,
        ));
    };
    let Some(fencing) = request.fencing else {
        return Ok(super::plans::FailoverDecision::Stop(
            super::plans::FailoverStop::FencingUnknown,
        ));
    };
    let plan = super::plans::FailoverPlan {
        fenced_writer: request.prior_writer,
        fencing_identity: fencing.fencing_identity,
        active_writer: request.replica.replica_identity,
        epoch: request.replica.binding.epoch,
        authority_decision: authority.decision_identity,
        policy_identity: request.policy_identity,
        idempotency_identity: request.idempotency_identity,
    };
    // The transition binds the fencing that admitted it and promotes exactly
    // the admitted replica at the epoch the replica reported.
    debug_assert_eq!(plan.fenced_writer, fencing.writer);
    debug_assert_eq!(plan.active_writer, request.replica.replica_identity);
    debug_assert_eq!(plan.epoch, request.active_epoch);
    debug_assert!(!super::checks::is_absent(
        plan.fencing_identity.content_identity()
    ));
    debug_assert_ne!(
        plan.active_writer.content_identity(),
        plan.fenced_writer.content_identity()
    );
    Ok(super::plans::FailoverDecision::Transition(plan))
}

/// Decide how one retention or deletion decision reaches enumerated copies.
///
/// An all-zero payload, active-hold, copy, or copy-hold identity is rejected
/// as absent, and an all-zero policy identity as no reviewed policy.
pub fn decide_propagation(
    request: &super::copies::PropagationRequest,
) -> Result<super::plans::PropagationDecision, super::Error> {
    super::checks::validate_propagation(request)?;
    let Some(now) = request.current_time else {
        return Ok(super::plans::PropagationDecision::Refuse(
            super::plans::PropagationRefusal::MissingClock,
        ));
    };
    let pending = steps::pending_copies(request, now);
    let resolved = steps::resolved_copies(request, now);
    // An enumeration of nothing is not evidence that every copy reported the
    // requested outcome, and neither is a list whose completeness was not
    // observed independently, so neither can complete a destructive operation.
    let is_enumerated = request.is_enumeration_complete && !request.copies.is_empty();
    let plan = super::plans::PropagationPlan {
        payload_identity: request.payload_identity,
        operation: request.operation,
        policy_identity: request.policy_identity,
        is_complete: is_enumerated && pending.is_empty(),
        pending,
        resolved,
        hold_identity: steps::applied_hold(request),
    };
    // Every enumerated copy lands in exactly one outcome bucket, and the plan
    // is complete only when a complete enumeration named something and nothing
    // is pending.
    debug_assert_eq!(plan.is_complete, is_enumerated && plan.pending.is_empty());
    debug_assert!(plan
        .pending
        .iter()
        .all(|item| !plan.resolved.contains(item)));
    debug_assert_eq!(
        plan.pending.len().saturating_add(plan.resolved.len()),
        request.copies.len()
    );
    Ok(steps::classify(plan))
}
