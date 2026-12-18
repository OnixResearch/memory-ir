pub(crate) struct SelectedClaim {
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    pub valid_until: i64,
}

pub(crate) struct SelectionOutcome {
    selected: Option<SelectedClaim>,
    abstention: Option<super::model::AbstentionReason>,
}

impl SelectionOutcome {
    pub(crate) const fn winner(selected: SelectedClaim) -> Self {
        Self {
            selected: Some(selected),
            abstention: None,
        }
    }

    pub(crate) const fn abstain(reason: super::model::AbstentionReason) -> Self {
        Self {
            selected: None,
            abstention: Some(reason),
        }
    }

    pub(crate) fn into_decision(
        self,
        request: &super::model::ConflictRequest<'_>,
    ) -> Result<super::model::ConflictDecision, super::issue::PolicyError> {
        if let Some(selected) = self.selected {
            return Ok(super::model::ConflictDecision::Resolve(
                super::transition::build_selected(request, selected),
            ));
        }
        if let Some(reason) = self.abstention {
            return Ok(super::model::ConflictDecision::Abstain(
                super::transition::build_abstention(request, reason),
            ));
        }
        Err(super::issue::PolicyError::InvalidClaims)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TemporalInput {
    pub current_time: i64,
    pub max_age_seconds: i64,
}

struct CandidateScore {
    index: usize,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    support: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Claims that pass the source, temporal, minimum-support, and veto rules,
/// ranked by valid support and then by identity. Only a claim that meets the
/// minimum support counts as vetoed.
struct Ranking {
    scores: alloc::vec::Vec<CandidateScore>,
    has_admitted_source: bool,
    has_vetoed_candidate: bool,
}

impl Ranking {
    /// The candidate with strictly the most valid support; a tie selects none.
    fn winner(&self) -> Option<&CandidateScore> {
        let top = self.scores.first()?;
        let is_tied = self
            .scores
            .get(1)
            .is_some_and(|next| next.support.len() == top.support.len());
        (!is_tied).then_some(top)
    }

    const fn empty_reason(&self) -> super::model::AbstentionReason {
        if !self.has_admitted_source {
            super::model::AbstentionReason::NoAdmittedSource
        } else if self.has_vetoed_candidate {
            super::model::AbstentionReason::CounterexampleVeto
        } else {
            super::model::AbstentionReason::InsufficientSupport
        }
    }
}

fn rank(
    policy: &super::contract::MemoryPolicy,
    claims: &[super::model::ClaimFacts],
    temporal: TemporalInput,
) -> Ranking {
    let mut ranking = Ranking {
        scores: alloc::vec::Vec::with_capacity(claims.len()),
        has_admitted_source: false,
        has_vetoed_candidate: false,
    };
    for (index, claim) in claims.iter().enumerate() {
        if !policy.admits_source(super::contract::SourceScopeRef {
            authority: claim.source_authority.as_str(),
            scope: claim.source_scope.as_str(),
        }) {
            continue;
        }
        ranking.has_admitted_source = true;
        if !claim_is_current(claim, temporal) {
            continue;
        }
        let support = valid_support(claim.support.as_slice(), temporal.current_time);
        // A claim below the minimum support is no candidate, so a
        // counterexample to it vetoes nothing.
        if support.len() < usize::from(policy.minimum_support().count()) {
            continue;
        }
        let has_counterexample = claim
            .counterexamples
            .iter()
            .any(|fact| evidence_is_current(*fact, temporal.current_time));
        if has_counterexample && policy.counterexample_veto() {
            ranking.has_vetoed_candidate = true;
            continue;
        }
        ranking.scores.push(CandidateScore {
            index,
            identity: claim.identity,
            support,
        });
    }
    ranking.scores.sort_by(|left, right| {
        right
            .support
            .len()
            .cmp(&left.support.len())
            .then_with(|| left.identity.cmp(&right.identity))
    });
    ranking
}

pub(crate) fn evaluate_claims(
    policy: &super::contract::MemoryPolicy,
    claims: &[super::model::ClaimFacts],
    current_time: i64,
) -> Result<SelectionOutcome, super::issue::PolicyError> {
    let temporal = TemporalInput {
        current_time,
        max_age_seconds: policy.max_age_seconds(),
    };
    let mut ranking = rank(policy, claims, temporal);
    if ranking.scores.is_empty() {
        return Ok(SelectionOutcome::abstain(ranking.empty_reason()));
    }
    // Every candidate's validity starts at the policy's temporal bound, so an
    // unrepresentable bound refuses the decision even when it would abstain.
    current_time
        .checked_add(temporal.max_age_seconds)
        .ok_or(super::issue::PolicyError::TemporalOverflow)?;
    if ranking.winner().is_none() {
        return Ok(SelectionOutcome::abstain(
            super::model::AbstentionReason::EqualSupport,
        ));
    }
    let winner = ranking.scores.swap_remove(0);
    let valid_until = selected_valid_until(&claims[winner.index], temporal)?;
    debug_assert!(winner.support.len() >= usize::from(policy.minimum_support().count()));
    debug_assert!(valid_until > current_time);
    Ok(SelectionOutcome::winner(SelectedClaim {
        identity: winner.identity,
        evidence: winner.support,
        valid_until,
    }))
}

/// The claim current policy selects from current claims, or none when it
/// would abstain.
pub(crate) fn current_selection(
    policy: &super::contract::MemoryPolicy,
    claims: &[super::model::ClaimFacts],
    current_time: i64,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let temporal = TemporalInput {
        current_time,
        max_age_seconds: policy.max_age_seconds(),
    };
    rank(policy, claims, temporal)
        .winner()
        .map(|winner| winner.identity)
}

pub(crate) fn valid_support(
    facts: &[super::model::EvidenceFact],
    current_time: i64,
) -> alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let mut identities: alloc::vec::Vec<_> = facts
        .iter()
        .copied()
        .filter(|fact| evidence_is_current(*fact, current_time))
        .map(|fact| fact.identity)
        .collect();
    identities.sort();
    identities.dedup();
    identities
}

pub(crate) const fn evidence_is_current(
    fact: super::model::EvidenceFact,
    current_time: i64,
) -> bool {
    if !fact.admitted || fact.retracted {
        return false;
    }
    if let Some(valid_until) = fact.valid_until {
        return current_time < valid_until;
    }
    true
}

pub(crate) fn claim_is_current(claim: &super::model::ClaimFacts, temporal: TemporalInput) -> bool {
    let Some(age) = temporal.current_time.checked_sub(claim.recorded_at) else {
        return false;
    };
    if age < 0 || age > temporal.max_age_seconds {
        return false;
    }
    if let Some(valid_until) = claim.valid_until {
        return temporal.current_time < valid_until;
    }
    true
}

pub(crate) fn selected_valid_until(
    claim: &super::model::ClaimFacts,
    temporal: TemporalInput,
) -> Result<i64, super::issue::PolicyError> {
    let mut valid_until = temporal
        .current_time
        .checked_add(temporal.max_age_seconds)
        .ok_or(super::issue::PolicyError::TemporalOverflow)?;
    if let Some(claim_until) = claim.valid_until {
        valid_until = core::cmp::min(valid_until, claim_until);
    }
    // The claim stops being current once it is older than the policy's
    // maximum age, and the resolution then reopens, so it expires then too.
    // The selected claim is current, so `recorded_at` is at most the current
    // time and the first sum fits; the bound overflows only when it would lie
    // past the policy bound above, and then bounds nothing.
    if let Some(age_until) = claim
        .recorded_at
        .checked_add(temporal.max_age_seconds)
        .and_then(|oldest| oldest.checked_add(1))
    {
        valid_until = core::cmp::min(valid_until, age_until);
    }
    // Only evidence that still supports the claim at decision time may bound the
    // resolution: an already expired fact contributes no support and must not
    // cap validity in the past.
    for fact in claim
        .support
        .iter()
        .filter(|fact| evidence_is_current(**fact, temporal.current_time))
    {
        if let Some(evidence_until) = fact.valid_until {
            valid_until = core::cmp::min(valid_until, evidence_until);
        }
    }
    Ok(valid_until)
}
