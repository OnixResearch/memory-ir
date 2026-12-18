/// Decide whether an external shell may execute one exact promotion plan.
#[must_use]
pub fn decide_promotion(request: super::PromotionRequest) -> super::PromotionDecision {
    if request.verdict != super::EvaluationVerdict::LearnedSelected {
        return denied(super::PromotionDenial::CandidateNotSelected);
    }
    if !roles_are_separate(&request) {
        return denied(super::PromotionDenial::RoleSeparationFailed);
    }
    if !request.review_passed || !request.verification_passed {
        return denied(super::PromotionDenial::ReviewFailed);
    }
    if request.judge_veto {
        return denied(super::PromotionDenial::JudgeVetoed);
    }
    if !recovery_is_bound(&request) {
        return denied(super::PromotionDenial::RecoveryBindingMissing);
    }
    if !authority_is_current(&request) {
        return denied(super::PromotionDenial::AuthorityDenied);
    }
    debug_assert_ne!(request.proposer, request.promoter);
    debug_assert_eq!(request.authority.candidate, request.candidate);
    super::PromotionDecision::planned(super::PromotionPlan {
        candidate: request.candidate,
        parent_snapshot: request.parent_snapshot,
        rollback: request.rollback,
        review: request.review,
        verification: request.verification,
        authority_decision: request.authority.decision_identity,
        promoter: request.promoter,
        effect_observed: false,
    })
}

const fn denied(reason: super::PromotionDenial) -> super::PromotionDecision {
    super::PromotionDecision::denied(reason)
}

pub fn roles_are_separate(request: &super::PromotionRequest) -> bool {
    let roles = [
        request.proposer,
        request.reviewer,
        request.verifier,
        request.judge,
        request.promoter,
    ];
    !roles.iter().enumerate().any(|(index, actor)| {
        actor.digest_bytes() == [0; 32] || roles[index.saturating_add(1)..].contains(actor)
    })
}

pub fn recovery_is_bound(request: &super::PromotionRequest) -> bool {
    request.parent_snapshot.content_identity().digest_bytes() != [0; 32]
        && request.current_snapshot == request.parent_snapshot
        && request.rollback.content_identity().digest_bytes() != [0; 32]
        && request.review.content_identity().digest_bytes() != [0; 32]
        && request.verification.content_identity().digest_bytes() != [0; 32]
}

pub fn authority_is_current(request: &super::PromotionRequest) -> bool {
    // An authority over the absent candidate names nothing, so the equal scope
    // below cannot make it current.
    request.candidate.content_identity().digest_bytes() != [0; 32]
        && request.authority.can_promote
        && request.authority.candidate == request.candidate
        && request.authority.actor == request.promoter
        && request.authority.decision_identity.digest_bytes() != [0; 32]
        && request.authority.observed_at <= request.current_time
        && request.current_time < request.authority.valid_until
}
