/// Decide one conflict transition without executing repository effects.
pub fn decide_conflict(
    request: super::model::ConflictRequest<'_>,
) -> Result<super::model::ConflictDecision, super::issue::PolicyError> {
    let current_time = validate_request(&request)?;
    debug_assert_eq!(request.policy_identity, Some(request.policy.identity()));
    debug_assert_eq!(
        request.prior_state.conflict_identity(),
        request.conflict_identity
    );
    if let super::model::ConflictState::Resolved(resolution) = request.prior_state {
        let reasons = reopening_reasons(&request, resolution, current_time);
        if reasons.is_empty() {
            return Ok(super::model::ConflictDecision::KeepOpen(
                super::model::KeepOpenDecision {
                    reason: super::model::KeepOpenReason::ResolutionStillCurrent,
                    use_excluded: false,
                },
            ));
        }
        if !has_current_capability(
            request.actor,
            request.policy,
            super::contract::ResolverCapability::Reopen,
            current_time,
        ) {
            return Ok(super::model::ConflictDecision::KeepOpen(
                super::model::KeepOpenDecision {
                    reason: super::model::KeepOpenReason::ReopeningAuthorityRequired,
                    use_excluded: true,
                },
            ));
        }
        return Ok(super::model::ConflictDecision::Reopen(
            super::transition::build_reopening(&request, resolution, reasons),
        ));
    }
    let evaluation =
        super::evaluation::evaluate_claims(request.policy, request.claims, current_time)?;
    if !has_current_capability(
        request.actor,
        request.policy,
        super::contract::ResolverCapability::Resolve,
        current_time,
    ) {
        return Ok(super::model::ConflictDecision::KeepOpen(
            super::model::KeepOpenDecision {
                reason: super::model::KeepOpenReason::ResolverAuthorityRequired,
                use_excluded: true,
            },
        ));
    }
    evaluation.into_decision(&request)
}

pub(crate) fn validate_request(
    request: &super::model::ConflictRequest<'_>,
) -> Result<i64, super::issue::PolicyError> {
    // The all-zero identity names no policy bytes, so it names no policy.
    let policy_identity = request
        .policy_identity
        .filter(|identity| !is_zero(*identity))
        .ok_or(super::issue::PolicyError::MissingPolicyIdentity)?;
    if policy_identity != request.policy.identity() {
        return Err(super::issue::PolicyError::PolicyIdentityMismatch);
    }
    let current_time = request
        .current_time
        .ok_or(super::issue::PolicyError::MissingCurrentTime)?;
    if request.prior_state.conflict_identity() != request.conflict_identity {
        return Err(super::issue::PolicyError::ConflictIdentityMismatch);
    }
    validate_bound_identities(request)?;
    validate_claims(request)?;
    validate_role_identities(request)?;
    validate_transition_identities(request)?;
    Ok(current_time)
}

/// Every identity a decision binds must name content: the conflict, the new
/// transition and its event, the authority decision, and the prior state's
/// transition artifact, which a reopening records as its lineage. Claim and
/// evidence identities are checked with their claims.
pub(crate) fn validate_bound_identities(
    request: &super::model::ConflictRequest<'_>,
) -> Result<(), super::issue::PolicyError> {
    let is_unbound = is_zero(request.conflict_identity)
        || is_zero(request.transition_artifact_identity)
        || is_zero(request.event_identity)
        || is_zero(request.actor.decision_identity)
        || request
            .prior_state
            .transition_artifact_identity()
            .is_some_and(is_zero);
    if is_unbound {
        return Err(super::issue::PolicyError::MissingIdentity);
    }
    Ok(())
}

/// The all-zero digest is the absent identity.
pub(crate) fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

pub(crate) fn validate_claims(
    request: &super::model::ConflictRequest<'_>,
) -> Result<(), super::issue::PolicyError> {
    // The conflict groups its claims, so no claim may be the conflict itself.
    // Checked before any claim's evidence, so that a conflict which one claim
    // is and another cites is refused the same way in either claim order.
    if request.claims.len() < 2
        || request.claims.len() > 64
        || request
            .claims
            .iter()
            .any(|claim| claim.identity == request.conflict_identity)
    {
        return Err(super::issue::PolicyError::InvalidClaims);
    }
    let mut identities = alloc::collections::BTreeSet::new();
    // One evidence identity names one artifact, so every claim that lists it
    // must report the same facts about it; otherwise a decision would read
    // whichever claim comes first.
    let mut facts = alloc::collections::BTreeMap::new();
    let prior_artifact = request.prior_state.transition_artifact_identity();
    let excluded = request.prior_state.excluded_resolution();
    for claim in request.claims {
        if is_zero(claim.identity) {
            return Err(super::issue::PolicyError::MissingIdentity);
        }
        let is_claim_family = claim.family
            == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
            || claim.family
                == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim;
        if !is_claim_family || !identities.insert(claim.identity) {
            return Err(super::issue::PolicyError::InvalidClaims);
        }
        validate_evidence(claim)?;
        for fact in claim.support.iter().chain(claim.counterexamples.iter()) {
            // Evidence is an artifact other than the claim it bears on, the
            // conflict that groups the claims, and the conflict's own
            // transitions, decided from these claims: the prior state's
            // artifact and the resolution a reopened prior state excluded.
            // Citing any of them, whatever facts the entry reports, would let
            // a claim support or veto itself.
            let is_self_cited = fact.identity == claim.identity
                || fact.identity == request.conflict_identity
                || prior_artifact == Some(fact.identity)
                || excluded == Some(fact.identity);
            if is_self_cited {
                return Err(super::issue::PolicyError::InvalidEvidence);
            }
            if *facts.entry(fact.identity).or_insert(*fact) != *fact {
                return Err(super::issue::PolicyError::InvalidEvidence);
            }
        }
    }
    let mut retained = request.prior_state.claims().to_vec();
    let mut observed: alloc::vec::Vec<_> =
        request.claims.iter().map(|claim| claim.identity).collect();
    retained.sort();
    observed.sort();
    if retained != observed {
        return Err(super::issue::PolicyError::StateClaimMismatch);
    }
    debug_assert_eq!(identities.len(), request.claims.len());
    debug_assert_eq!(retained, observed);
    Ok(())
}

pub(crate) fn validate_evidence(
    claim: &super::model::ClaimFacts,
) -> Result<(), super::issue::PolicyError> {
    if claim.support.len() > 64 || claim.counterexamples.len() > 64 {
        return Err(super::issue::PolicyError::InvalidEvidence);
    }
    // An absent identity would otherwise count toward minimum support.
    let mut identities = alloc::collections::BTreeSet::new();
    for fact in claim.support.iter().chain(claim.counterexamples.iter()) {
        if is_zero(fact.identity) {
            return Err(super::issue::PolicyError::MissingIdentity);
        }
        if !identities.insert(fact.identity) {
            return Err(super::issue::PolicyError::InvalidEvidence);
        }
    }
    Ok(())
}

/// The policy and the authority decision are artifacts of their own: neither
/// may be the conflict, a claim, or an evidence entry, nor the other.
pub(crate) fn validate_role_identities(
    request: &super::model::ConflictRequest<'_>,
) -> Result<(), super::issue::PolicyError> {
    let policy_identity = request.policy.identity();
    let decision_identity = request.actor.decision_identity;
    if policy_identity == decision_identity
        || is_conflict_input(request, policy_identity)
        || is_conflict_input(request, decision_identity)
    {
        return Err(super::issue::PolicyError::RoleIdentityConflict);
    }
    Ok(())
}

/// The new transition and its event name new artifacts: neither may be the
/// other, or an identity the request already binds, namely the conflict, a
/// claim, an evidence entry, the policy, the authority decision, the prior
/// state's transition artifact, the policy and evidence identities the prior
/// state records, or the resolution a reopened prior state excluded. The
/// prior state's artifact may not be the conflict, a claim, the policy, the
/// policy the prior state records, or the authority decision.
pub(crate) fn validate_transition_identities(
    request: &super::model::ConflictRequest<'_>,
) -> Result<(), super::issue::PolicyError> {
    let excluded = request.prior_state.excluded_resolution();
    let prior_policy = request.prior_state.policy_identity();
    let prior_evidence = request.prior_state.evidence();
    let is_bound = |identity| {
        is_conflict_input(request, identity)
            || identity == request.policy.identity()
            || identity == request.actor.decision_identity
            || request.prior_state.transition_artifact_identity() == Some(identity)
            || excluded == Some(identity)
            || prior_policy == Some(identity)
            || prior_evidence.contains(&identity)
    };
    // No decision names a transition after the conflict, a claim, the policy
    // it decides under, or the authority decision. The conflict and its claims
    // never change over the conflict's life, the prior state records the
    // policy that decided it, and a later policy or authority decision can
    // share an earlier artifact's identity only by being those same bytes, so
    // a prior state whose artifact is one of them was never planned.
    let is_prior_misnamed = request
        .prior_state
        .transition_artifact_identity()
        .is_some_and(|identity| {
            identity == request.conflict_identity
                || identity == request.policy.identity()
                || identity == request.actor.decision_identity
                || prior_policy == Some(identity)
                || request
                    .claims
                    .iter()
                    .any(|claim| claim.identity == identity)
        });
    if request.transition_artifact_identity == request.event_identity
        || is_bound(request.transition_artifact_identity)
        || is_bound(request.event_identity)
        || is_prior_misnamed
    {
        return Err(super::issue::PolicyError::TransitionIdentityConflict);
    }
    Ok(())
}

/// Whether one identity is the conflict, one of its claims, or a support or
/// counterexample entry of any claim.
pub(crate) fn is_conflict_input(
    request: &super::model::ConflictRequest<'_>,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> bool {
    identity == request.conflict_identity
        || request.claims.iter().any(|claim| {
            claim.identity == identity
                || claim
                    .support
                    .iter()
                    .chain(claim.counterexamples.iter())
                    .any(|fact| fact.identity == identity)
        })
}

pub(crate) fn has_current_capability(
    actor: &super::model::ActorFacts,
    policy: &super::contract::MemoryPolicy,
    required: super::contract::ResolverCapability,
    current_time: i64,
) -> bool {
    actor.observed_at <= current_time
        && current_time < actor.valid_until
        && actor.capabilities.contains(&required)
        && policy.resolver_capabilities().contains(&required)
}

pub(crate) fn reopening_reasons(
    request: &super::model::ConflictRequest<'_>,
    resolution: &super::model::ResolutionState,
    current_time: i64,
) -> alloc::vec::Vec<super::model::ReopenReason> {
    let mut reasons = alloc::vec::Vec::with_capacity(4);
    debug_assert_eq!(resolution.conflict_identity, request.conflict_identity);
    debug_assert!(request.claims.len() >= 2);
    if resolution.policy_identity != request.policy.identity() {
        reasons.push(super::model::ReopenReason::PolicyDrift);
    }
    if current_time >= resolution.valid_until {
        reasons.push(super::model::ReopenReason::TemporalExpiry);
    }
    for identity in &resolution.evidence {
        match find_evidence(request.claims, *identity) {
            Some(fact) if fact.retracted => {
                reasons.push(super::model::ReopenReason::EvidenceRetracted);
            }
            Some(fact) if !fact.admitted => {
                reasons.push(super::model::ReopenReason::SupportInvalidated);
            }
            Some(fact) if fact.valid_until.is_some_and(|until| current_time >= until) => {
                reasons.push(super::model::ReopenReason::TemporalExpiry);
            }
            Some(_) => {}
            None => reasons.push(super::model::ReopenReason::SupportInvalidated),
        }
    }
    // A resolution rests on the distinct support it recorded. None at all is
    // never a basis, and fewer than the minimum of the policy that made it is
    // not one either. A resolution made under another policy reopens for that
    // drift, and that policy's minimum may have been lower.
    let recorded = resolution
        .evidence
        .iter()
        .collect::<alloc::collections::BTreeSet<_>>()
        .len();
    if recorded == 0
        || (resolution.policy_identity == request.policy.identity()
            && recorded < usize::from(request.policy.minimum_support().count()))
    {
        reasons.push(super::model::ReopenReason::SupportInvalidated);
    }
    if let Some(claim) = request
        .claims
        .iter()
        .find(|claim| claim.identity == resolution.selected_claim)
    {
        if !super::evaluation::claim_is_current(
            claim,
            super::evaluation::TemporalInput {
                current_time,
                max_age_seconds: request.policy.max_age_seconds(),
            },
        ) {
            reasons.push(super::model::ReopenReason::TemporalExpiry);
        }
    } else {
        reasons.push(super::model::ReopenReason::SupportInvalidated);
    }
    // A resolution whose recorded inputs all still hold can still be stale:
    // a counterexample may now veto its claim, or another claim may now match
    // or exceed its valid support. Current policy decides that from current
    // claims, the same way it would decide an open conflict.
    if reasons.is_empty()
        && super::evaluation::current_selection(request.policy, request.claims, current_time)
            != Some(resolution.selected_claim)
    {
        reasons.push(super::model::ReopenReason::SelectionChanged);
    }
    reasons.sort();
    reasons.dedup();
    reasons
}

pub(crate) fn find_evidence(
    claims: &[super::model::ClaimFacts],
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Option<super::model::EvidenceFact> {
    // Validated claims agree on every shared evidence identity, so the first
    // copy is the only one.
    claims
        .iter()
        .flat_map(|claim| claim.support.iter().chain(claim.counterexamples.iter()))
        .find(|fact| fact.identity == identity)
        .copied()
}
