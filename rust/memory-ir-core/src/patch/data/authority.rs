/// Current external promotion authority facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromotionAuthorityFacts {
    /// External authority decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authorized promotion actor.
    pub actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact candidate scope.
    pub candidate: crate::patch::ProposalIdentity,
    /// Whether promotion is permitted.
    pub can_promote: bool,
    /// Authority observation time.
    pub observed_at: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
}

/// Complete role-separated promotion request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromotionRequest {
    /// Candidate under review.
    pub candidate: crate::patch::ProposalIdentity,
    /// External evaluation verdict.
    pub verdict: super::EvaluationVerdict,
    /// Actor that produced the candidate.
    pub proposer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independent reviewer actor.
    pub reviewer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independent verifier actor.
    pub verifier: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independent judge actor.
    pub judge: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Actor that may execute an approved promotion.
    pub promoter: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable reviewer record.
    pub review: crate::patch::ReviewIdentity,
    /// Immutable verifier record.
    pub verification: crate::patch::ReviewIdentity,
    /// Whether selected review checks passed.
    pub review_passed: bool,
    /// Whether deterministic verification passed.
    pub verification_passed: bool,
    /// Judge veto fact.
    pub judge_veto: bool,
    /// Immutable parent snapshot.
    pub parent_snapshot: crate::patch::SnapshotIdentity,
    /// Current snapshot observed by the shell.
    pub current_snapshot: crate::patch::SnapshotIdentity,
    /// Exact rollback plan.
    pub rollback: crate::patch::RollbackIdentity,
    /// Current explicit time.
    pub current_time: i64,
    /// Current external promotion authority.
    pub authority: PromotionAuthorityFacts,
}

/// Deterministic reason that promotion remained unavailable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromotionDenial {
    /// The learned candidate was not selected.
    CandidateNotSelected,
    /// Proposer, reviewer, verifier, judge, or promoter overlapped.
    RoleSeparationFailed,
    /// Review or verification did not pass.
    ReviewFailed,
    /// The judge vetoed promotion.
    JudgeVetoed,
    /// Parent snapshot changed or rollback was absent.
    RecoveryBindingMissing,
    /// Promotion authority was absent, expired, or mismatched.
    AuthorityDenied,
}

/// Planned external promotion. It is not an observed effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromotionPlan {
    /// Exact candidate.
    pub candidate: crate::patch::ProposalIdentity,
    /// Immutable parent snapshot.
    pub parent_snapshot: crate::patch::SnapshotIdentity,
    /// Exact rollback plan.
    pub rollback: crate::patch::RollbackIdentity,
    /// Reviewer record.
    pub review: crate::patch::ReviewIdentity,
    /// Verifier record.
    pub verification: crate::patch::ReviewIdentity,
    /// Authority decision required by the shell.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authorized external promoter.
    pub promoter: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Always false in the functional core.
    pub effect_observed: bool,
}

/// Pure promotion decision with exactly one denial or plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromotionDecision {
    denial: Option<PromotionDenial>,
    plan: Option<PromotionPlan>,
}

impl PromotionDecision {
    pub(in crate::patch) const fn denied(reason: PromotionDenial) -> Self {
        Self {
            denial: Some(reason),
            plan: None,
        }
    }

    pub(in crate::patch) const fn planned(plan: PromotionPlan) -> Self {
        Self {
            denial: None,
            plan: Some(plan),
        }
    }

    /// Return the denial reason when no protected plan exists.
    #[must_use]
    pub const fn denial(self) -> Option<PromotionDenial> {
        self.denial
    }

    /// Return the exact protected plan when promotion passed.
    #[must_use]
    pub const fn plan(self) -> Option<PromotionPlan> {
        self.plan
    }
}
