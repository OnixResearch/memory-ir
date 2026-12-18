/// Explicit durable facts supplied to crash recovery.
pub struct RecoveryRequest<'a> {
    /// Original admitted transaction plan.
    pub plan: &'a super::transition::TransactionPlan,
    /// Last durably observed phase.
    pub observed_phase: super::snapshot::ObservedPhase,
    /// Transaction identity observed by the adapter.
    pub observed_transaction: super::identities::TransactionIdentity,
    /// Transition epoch observed by the adapter.
    pub observed_transition_epoch: super::identities::EpochIdentity,
    /// Publication target observed by the adapter.
    pub observed_publication_epoch: super::identities::EpochIdentity,
    /// Current external authority observation.
    pub current_authority: super::transition::AuthorityFacts,
    /// Explicit current time.
    pub current_time: Option<i64>,
}

/// Pure recovery action for exactly one missing phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryDecision {
    /// Abort a prepared transaction that never committed.
    AbortPrepared,
    /// Request only the missing active-pointer publication.
    Publish(super::transition::PublicationRequest),
    /// Record caller acknowledgement without repeating publication.
    Acknowledge,
    /// Return an already complete outcome without another effect.
    Complete,
    /// Stop because no durable commit exists.
    StopBeforeCommit,
    /// Retain a committed inactive epoch because publication is not authorized.
    CommittedUnpublished,
}

/// Decide recovery from observed durable facts without repeating completed effects.
pub fn decide_recovery(
    request: RecoveryRequest<'_>,
) -> Result<RecoveryDecision, super::issue::TransitionError> {
    validate_recovery_binding(&request)?;
    if request.observed_phase == super::snapshot::ObservedPhase::Prepared {
        return Ok(RecoveryDecision::AbortPrepared);
    }
    if request.observed_phase == super::snapshot::ObservedPhase::FailedBeforeCommit {
        return Ok(RecoveryDecision::StopBeforeCommit);
    }
    if request.observed_phase == super::snapshot::ObservedPhase::Published {
        return Ok(RecoveryDecision::Acknowledge);
    }
    if request.observed_phase == super::snapshot::ObservedPhase::Acknowledged {
        return Ok(RecoveryDecision::Complete);
    }
    if request.observed_phase == super::snapshot::ObservedPhase::PublicationUncertain {
        return Ok(RecoveryDecision::CommittedUnpublished);
    }
    decide_committed_recovery(&request)
}

pub(crate) fn validate_recovery_binding(
    request: &RecoveryRequest<'_>,
) -> Result<(), super::issue::TransitionError> {
    let is_matching = request.observed_transaction == request.plan.transaction_identity
        && request.observed_transition_epoch == request.plan.epoch.identity()
        && request.observed_publication_epoch == request.plan.publication.epoch;
    if !is_matching {
        return Err(super::issue::TransitionError::RecoveryIdentityMismatch);
    }
    Ok(())
}

pub(crate) fn decide_committed_recovery(
    request: &RecoveryRequest<'_>,
) -> Result<RecoveryDecision, super::issue::TransitionError> {
    let current_time = request
        .current_time
        .ok_or(super::issue::TransitionError::MissingCurrentTime)?;
    let authority = request.current_authority;
    let is_current = authority.observed_at <= current_time && current_time < authority.valid_until;
    let is_bound = authority.decision_identity == request.plan.authority_decision_identity;
    if !is_current || !is_bound || !authority.can_publish {
        return Ok(RecoveryDecision::CommittedUnpublished);
    }
    Ok(RecoveryDecision::Publish(request.plan.publication))
}
