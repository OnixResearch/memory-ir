pub(crate) fn build_selected(
    request: &super::model::ConflictRequest<'_>,
    selected: super::evaluation::SelectedClaim,
) -> super::model::TransitionPlan {
    let claims = retained_claims(request.claims);
    let evidence = retained_evidence(request.claims);
    debug_assert!(claims.len() >= 2);
    debug_assert!(!selected.evidence.is_empty());
    let next_state = super::model::ConflictState::Resolved(super::model::ResolutionState {
        artifact_identity: request.transition_artifact_identity,
        conflict_identity: request.conflict_identity,
        selected_claim: selected.identity,
        claims: claims.clone(),
        evidence: selected.evidence,
        policy_identity: request.policy.identity(),
        valid_until: selected.valid_until,
    });
    build_plan(PlanInput {
        request,
        next_state,
        retained_claims: claims,
        retained_evidence: evidence,
        selected_claim: Some(selected.identity),
        status: super::model::PlannedStatus::Resolved,
    })
}

pub(crate) fn build_abstention(
    request: &super::model::ConflictRequest<'_>,
    reason: super::model::AbstentionReason,
) -> super::model::TransitionPlan {
    let claims = retained_claims(request.claims);
    let evidence = retained_evidence(request.claims);
    debug_assert!(claims.len() >= 2);
    debug_assert_ne!(
        request.transition_artifact_identity,
        request.conflict_identity
    );
    let next_state = super::model::ConflictState::Abstained(super::model::AbstentionState {
        artifact_identity: request.transition_artifact_identity,
        conflict_identity: request.conflict_identity,
        claims: claims.clone(),
        evidence: evidence.clone(),
        policy_identity: request.policy.identity(),
        reason,
    });
    build_plan(PlanInput {
        request,
        next_state,
        retained_claims: claims,
        retained_evidence: evidence,
        selected_claim: None,
        status: super::model::PlannedStatus::Abstained,
    })
}

pub(crate) fn build_reopening(
    request: &super::model::ConflictRequest<'_>,
    resolution: &super::model::ResolutionState,
    reasons: alloc::vec::Vec<super::model::ReopenReason>,
) -> super::model::TransitionPlan {
    let claims = retained_claims(request.claims);
    let evidence = retained_evidence(request.claims);
    debug_assert!(claims.len() >= 2);
    debug_assert!(!reasons.is_empty());
    let next_state = super::model::ConflictState::Reopened(super::model::ReopenedState {
        artifact_identity: request.transition_artifact_identity,
        conflict_identity: request.conflict_identity,
        prior_resolution: resolution.artifact_identity,
        claims: claims.clone(),
        evidence: evidence.clone(),
        policy_identity: request.policy.identity(),
        reasons,
    });
    build_plan(PlanInput {
        request,
        next_state,
        retained_claims: claims,
        retained_evidence: evidence,
        selected_claim: None,
        status: super::model::PlannedStatus::Reopened,
    })
}

struct PlanInput<'request, 'data> {
    request: &'request super::model::ConflictRequest<'data>,
    next_state: super::model::ConflictState,
    retained_claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    retained_evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    selected_claim: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    status: super::model::PlannedStatus,
}

fn build_plan(input: PlanInput<'_, '_>) -> super::model::TransitionPlan {
    super::model::TransitionPlan {
        next_state: input.next_state,
        effect: super::model::ConflictEffectPlan {
            artifact_identity: input.request.transition_artifact_identity,
            conflict_identity: input.request.conflict_identity,
            retained_claims: input.retained_claims,
            retained_evidence: input.retained_evidence,
            selected_claim: input.selected_claim,
            status: input.status,
            event_identity: input.request.event_identity,
            authority_decision_identity: input.request.actor.decision_identity,
            effect_observed: false,
        },
    }
}

pub(crate) fn retained_claims(
    claims: &[super::model::ClaimFacts],
) -> alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let mut identities: alloc::vec::Vec<_> = claims.iter().map(|claim| claim.identity).collect();
    identities.sort();
    identities
}

pub(crate) fn retained_evidence(
    claims: &[super::model::ClaimFacts],
) -> alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let mut identities: alloc::vec::Vec<_> = claims
        .iter()
        .flat_map(|claim| claim.support.iter().chain(claim.counterexamples.iter()))
        .map(|fact| fact.identity)
        .collect();
    identities.sort();
    identities.dedup();
    identities
}
