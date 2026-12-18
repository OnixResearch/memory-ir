//! Bounded validation for recovery input.
//!
//! These checks reject malformed or unbounded input. Policy refusals are
//! returned as decisions, never as errors.

/// Return whether one authority observation covers the current instant.
pub(super) fn is_current(
    authority: super::model::AuthorityFacts,
    current_time: Option<i64>,
) -> bool {
    let Some(now) = current_time else {
        return false;
    };
    authority.observed_at <= now && now < authority.valid_until
}

/// Return whether one authority observation names a decision at all.
///
/// The all-zero digest is the repository-wide "no decision observed" sentinel;
/// it never authorizes a role transition or a restore publication.
pub(super) fn is_bound(authority: super::model::AuthorityFacts) -> bool {
    authority.decision_identity.digest_bytes() != [0; 32]
}

/// Reject an epoch binding that names an absent identity, names its own
/// parent, or repeats a complete-state identity.
pub(super) fn validate_binding(binding: &super::model::EpochBinding) -> Result<(), super::Error> {
    let is_self_parent = binding.parent == Some(binding.epoch);
    let identities = [
        binding.content_identity,
        binding.graph_identity,
        binding.history_identity,
    ];
    let is_repeated = identities
        .iter()
        .enumerate()
        .any(|(index, identity)| identities[..index].contains(identity));
    // The all-zero digest is the absent identity, so a binding that names it
    // as its epoch, its parent, or a complete-state identity binds nothing.
    let is_unbound = is_absent(binding.epoch.content_identity())
        || binding
            .parent
            .is_some_and(|parent| is_absent(parent.content_identity()))
        || identities.into_iter().any(is_absent);
    if is_self_parent || is_repeated || is_unbound {
        return Err(super::Error::InvalidEpochBinding);
    }
    debug_assert_ne!(binding.content_identity, binding.graph_identity);
    debug_assert_ne!(binding.content_identity, binding.history_identity);
    debug_assert_ne!(binding.graph_identity, binding.history_identity);
    debug_assert!(binding.parent != Some(binding.epoch));
    debug_assert!(!is_absent(binding.epoch.content_identity()));
    debug_assert!(!identities.into_iter().any(is_absent));
    Ok(())
}

/// Return whether one identity is the all-zero absent sentinel.
pub(super) fn is_absent(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

/// Reject a required identity that is the all-zero absent sentinel.
pub(super) fn require(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    field: &'static str,
) -> Result<(), super::Error> {
    if is_absent(identity) {
        return Err(super::Error::MissingIdentity(field));
    }
    Ok(())
}

/// Reject a hold retention class whose hold identity is absent.
pub(super) fn require_hold(
    retention: super::model::RetentionClass,
    field: &'static str,
) -> Result<(), super::Error> {
    let super::model::RetentionClass::Held { hold_identity } = retention else {
        return Ok(());
    };
    require(hold_identity, field)
}

/// Reject replica facts that name an absent replica or source-writer identity.
pub(super) fn validate_replica(replica: &super::model::ReplicaFacts) -> Result<(), super::Error> {
    require(replica.replica_identity.content_identity(), "replica")?;
    require(replica.source_writer.content_identity(), "source_writer")
}

/// Reject a failover request that names an absent prior-writer, replica,
/// source-writer, idempotency, or request identity, or a retained prior
/// transition with an absent identity, whether or not that prior matches.
pub(super) fn validate_failover(
    request: &super::model::FailoverRequest,
) -> Result<(), super::Error> {
    require(request.prior_writer.content_identity(), "prior_writer")?;
    validate_replica(&request.replica)?;
    require(
        request.idempotency_identity.content_identity(),
        "idempotency",
    )?;
    require(request.request_identity, "request")?;
    let Some(prior) = request.prior else {
        return Ok(());
    };
    require(
        prior.idempotency_identity.content_identity(),
        "prior.idempotency",
    )?;
    require(prior.request_identity, "prior.request")?;
    require(
        prior.active_writer.content_identity(),
        "prior.active_writer",
    )
}

/// Reject a restore request that names an absent restore, backup, or reviewed
/// policy identity.
pub(super) fn validate_restore_identities(
    restore: super::identities::RestoreIdentity,
    backup: super::identities::BackupIdentity,
    policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), super::Error> {
    require(restore.content_identity(), "restore")?;
    require(backup.content_identity(), "backup")?;
    // The all-zero digest is the "no reviewed policy" sentinel, as for a
    // reviewed BackupPolicy; a staged copy observing the same zero binds none.
    if is_absent(policy) {
        return Err(super::Error::InvalidPolicy);
    }
    Ok(())
}

/// Reject a backup manifest that names an absent backup, repository, adapter,
/// or hold identity.
pub(super) fn validate_manifest(manifest: &super::model::Manifest) -> Result<(), super::Error> {
    require(manifest.backup_identity.content_identity(), "backup")?;
    require(manifest.repository_identity, "repository")?;
    require(manifest.adapter_identity, "adapter")?;
    require_hold(manifest.retention, "retention")
}

/// Reject a reviewed recovery policy with an unusable bound.
pub(super) fn validate_policy(policy: super::model::BackupPolicy) -> Result<(), super::Error> {
    // The all-zero digest is the "no reviewed policy" sentinel; every plan
    // records this identity as the policy that admitted it.
    if policy.policy_identity.digest_bytes() == [0; 32] {
        return Err(super::Error::InvalidPolicy);
    }
    if policy.max_copies == 0 || policy.max_lag_epochs == 0 {
        return Err(super::Error::InvalidPolicy);
    }
    debug_assert!(policy.max_copies > 0);
    debug_assert!(policy.max_lag_epochs > 0);
    Ok(())
}

/// Reject an authority observation window that runs backward.
pub(super) fn validate_authority(
    authority: super::model::AuthorityFacts,
) -> Result<(), super::Error> {
    if authority.valid_until <= authority.observed_at {
        return Err(super::Error::InvalidAuthorityWindow);
    }
    debug_assert!(authority.valid_until > authority.observed_at);
    Ok(())
}

/// Return whether an observed copy is complete and verified.
pub(super) fn is_verified_copy(facts: super::model::IntegrityFacts) -> bool {
    facts.is_verified() && facts.is_non_empty()
}

/// Reject duplicated or over-limit enumerated copies.
pub(super) fn validate_copies(
    copies: &[super::copies::CopyFacts],
    max_copies: u16,
) -> Result<(), super::Error> {
    if copies.len() > usize::from(max_copies) {
        return Err(super::Error::LimitExceeded("copies"));
    }
    let mut identities = alloc::collections::BTreeSet::new();
    let is_unique = copies
        .iter()
        .all(|copy| identities.insert(copy.copy_identity));
    if !is_unique {
        return Err(super::Error::DuplicateEntry("copies"));
    }
    debug_assert!(copies.len() <= usize::from(max_copies));
    debug_assert_eq!(identities.len(), copies.len());
    Ok(())
}

/// Validate the bounded shape of one propagation request.
///
/// The all-zero digest is the absent identity: a zero policy identity is no
/// reviewed policy, and a zero payload, active hold, copy, or copy hold
/// identity binds nothing.
pub(super) fn validate_propagation(
    request: &super::copies::PropagationRequest,
) -> Result<(), super::Error> {
    if request.max_copies == 0 || is_absent(request.policy_identity) {
        return Err(super::Error::InvalidPolicy);
    }
    validate_copies(&request.copies, request.max_copies)?;
    require(request.payload_identity.content_identity(), "payload")?;
    if let Some(hold) = request.active_hold {
        require(hold, "active_hold")?;
    }
    for copy in &request.copies {
        require(copy.copy_identity.content_identity(), "copy")?;
        require_hold(copy.retention, "copy.retention")?;
        if let Some(super::copies::CopyOutcome::Retained { retention }) = copy.outcome {
            require_hold(retention, "copy.outcome")?;
        }
    }
    Ok(())
}
