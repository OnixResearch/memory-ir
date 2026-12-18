#[test]
fn promotion_requires_roles_reviews_parent_rollback_and_current_authority() {
    let request = promotion_request();
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(request);
    assert!(decision.plan().is_some());
    if let Some(plan) = decision.plan() {
        assert!(!plan.effect_observed);
        assert_eq!(plan.promoter, crate::support::id(14));
    }

    let mut self_approved = request;
    self_approved.reviewer = self_approved.proposer;
    assert_denied(
        self_approved,
        neural_stream_memory_ir_core::patch::PromotionDenial::RoleSeparationFailed,
    );
    let mut vetoed = request;
    vetoed.judge_veto = true;
    assert_denied(
        vetoed,
        neural_stream_memory_ir_core::patch::PromotionDenial::JudgeVetoed,
    );
}

#[test]
fn losing_candidate_and_stale_authority_cannot_plan_promotion() {
    let mut losing = promotion_request();
    losing.verdict = neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
        neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
    );
    assert_denied(
        losing,
        neural_stream_memory_ir_core::patch::PromotionDenial::CandidateNotSelected,
    );

    let mut stale = promotion_request();
    stale.authority.valid_until = stale.current_time;
    assert_denied(
        stale,
        neural_stream_memory_ir_core::patch::PromotionDenial::AuthorityDenied,
    );
}

// Promotion authority must be bound to permission, candidate, actor, decision,
// and a non-future observation; the exact current instant remains admissible.
#[test]
fn promotion_authority_is_bound_and_current() {
    use neural_stream_memory_ir_core::patch::{PromotionDenial, ProposalIdentity};

    let mut cannot_promote = promotion_request();
    cannot_promote.authority.can_promote = false;
    let mut wrong_candidate = promotion_request();
    wrong_candidate.authority.candidate = ProposalIdentity::from_content(crate::support::id(2));
    let mut wrong_actor = promotion_request();
    wrong_actor.authority.actor = crate::support::id(15);
    let mut unbound_decision = promotion_request();
    unbound_decision.authority.decision_identity = crate::support::id(0);
    let mut future_observation = promotion_request();
    future_observation.authority.observed_at = future_observation.current_time + 1;

    for request in [
        cannot_promote,
        wrong_candidate,
        wrong_actor,
        unbound_decision,
        future_observation,
    ] {
        assert_denied(request, PromotionDenial::AuthorityDenied);
    }

    let mut current_observation = promotion_request();
    current_observation.authority.observed_at = current_observation.current_time;
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(current_observation);
    assert!(decision.plan().is_some());
    assert_eq!(decision.denial(), None);
}

fn assert_denied(
    request: neural_stream_memory_ir_core::patch::PromotionRequest,
    expected: neural_stream_memory_ir_core::patch::PromotionDenial,
) {
    assert_eq!(
        neural_stream_memory_ir_core::patch::decide_promotion(request).denial(),
        Some(expected)
    );
}

pub fn promotion_request() -> neural_stream_memory_ir_core::patch::PromotionRequest {
    let candidate =
        neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(crate::support::id(1));
    let snapshot =
        neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(crate::support::id(21));
    let request = neural_stream_memory_ir_core::patch::PromotionRequest {
        candidate,
        verdict: neural_stream_memory_ir_core::patch::EvaluationVerdict::LearnedSelected,
        proposer: crate::support::id(10),
        reviewer: crate::support::id(11),
        verifier: crate::support::id(12),
        judge: crate::support::id(13),
        promoter: crate::support::id(14),
        review: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            crate::support::id(31),
        ),
        verification: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            crate::support::id(32),
        ),
        review_passed: true,
        verification_passed: true,
        judge_veto: false,
        parent_snapshot: snapshot,
        current_snapshot: snapshot,
        rollback: neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(
            crate::support::id(22),
        ),
        current_time: 100,
        authority: neural_stream_memory_ir_core::patch::PromotionAuthorityFacts {
            decision_identity: crate::support::id(30),
            actor: crate::support::id(14),
            candidate,
            can_promote: true,
            observed_at: 90,
            valid_until: 110,
        },
    };
    assert_ne!(request.proposer, request.promoter);
    assert!(request.authority.can_promote);
    request
}

// A promotion authority scoped to the absent candidate names no patch, so an
// otherwise complete request must not plan a promotion for it.
#[test]
fn absent_candidate_identity_cannot_plan_promotion() {
    let mut absent = promotion_request();
    let unnamed =
        neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(crate::support::id(0));
    absent.candidate = unnamed;
    absent.authority.candidate = unnamed;
    assert_denied(
        absent,
        neural_stream_memory_ir_core::patch::PromotionDenial::AuthorityDenied,
    );
}

// A failed review or a failed verification each denies promotion on its own.
#[test]
fn failed_review_or_verification_denies_promotion() {
    let mut unverified = promotion_request();
    unverified.verification_passed = false;
    assert_denied(
        unverified,
        neural_stream_memory_ir_core::patch::PromotionDenial::ReviewFailed,
    );
    let mut unreviewed = promotion_request();
    unreviewed.review_passed = false;
    assert_denied(
        unreviewed,
        neural_stream_memory_ir_core::patch::PromotionDenial::ReviewFailed,
    );
}

// Promotion needs a bound parent, rollback, review and verification record.
#[test]
fn unbound_recovery_records_deny_promotion() {
    use neural_stream_memory_ir_core::patch::PromotionDenial;

    let mut missing_parent = promotion_request();
    missing_parent.parent_snapshot =
        neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
        );
    missing_parent.current_snapshot = missing_parent.parent_snapshot;
    assert_denied(missing_parent, PromotionDenial::RecoveryBindingMissing);

    let mut moved_parent = promotion_request();
    moved_parent.current_snapshot =
        neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([4; 32]),
        );
    assert_denied(moved_parent, PromotionDenial::RecoveryBindingMissing);

    let mut missing_rollback = promotion_request();
    missing_rollback.rollback = neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
    );
    assert_denied(missing_rollback, PromotionDenial::RecoveryBindingMissing);

    let mut missing_review = promotion_request();
    missing_review.review = neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
    );
    assert_denied(missing_review, PromotionDenial::RecoveryBindingMissing);

    let mut missing_verification = promotion_request();
    missing_verification.verification =
        neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
        );
    assert_denied(
        missing_verification,
        PromotionDenial::RecoveryBindingMissing,
    );
}
