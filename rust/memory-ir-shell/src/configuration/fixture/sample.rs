pub(super) const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(super) const fn evidence(
    byte: u8,
) -> neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
    neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
        identity: content(byte),
        admitted: true,
        retracted: false,
        valid_until: Some(100_000),
    }
}

struct ClaimDraft {
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    supporting_evidence: Vec<neural_stream_memory_ir_policy_core::resolution::EvidenceFact>,
    counterexamples: Vec<neural_stream_memory_ir_policy_core::resolution::EvidenceFact>,
    confidence_ppm: u32,
    salience_ppm: u32,
}

fn claim(
    draft: ClaimDraft,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::ClaimFacts,
    super::super::issue::PolicyLoadError,
> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::ClaimFacts {
            identity: draft.identity,
            family:
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            source_authority: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "authority",
                "research-observer",
            )
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
            source_scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "scope",
                "memory-evidence",
            )
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
            confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
                draft.confidence_ppm,
            )
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
            salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(
                draft.salience_ppm,
            )
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
            recorded_at: 100,
            valid_until: Some(100_000),
            support: draft.supporting_evidence,
            counterexamples: draft.counterexamples,
        },
    )
}

fn evidence_rows(
    bytes: &[u8],
) -> Vec<neural_stream_memory_ir_policy_core::resolution::EvidenceFact> {
    bytes.iter().copied().map(evidence).collect()
}

pub(super) fn winning_claims() -> Result<
    Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    super::super::issue::PolicyLoadError,
> {
    Ok(vec![
        claim(ClaimDraft {
            identity: content(10),
            supporting_evidence: evidence_rows(&[30, 31, 32]),
            counterexamples: Vec::new(),
            confidence_ppm: 100_000,
            salience_ppm: 1,
        })?,
        claim(ClaimDraft {
            identity: content(11),
            supporting_evidence: evidence_rows(&[33, 34]),
            counterexamples: Vec::new(),
            confidence_ppm: 1_000_000,
            salience_ppm: 1_000_000,
        })?,
    ])
}

pub(super) fn equal_claims() -> Result<
    Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    super::super::issue::PolicyLoadError,
> {
    let mut claims = winning_claims()?;
    let _removed = claims[0].support.pop();
    Ok(claims)
}

pub(super) fn insufficient_claims() -> Result<
    Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    super::super::issue::PolicyLoadError,
> {
    let mut claims = winning_claims()?;
    claims[0].support.truncate(1);
    claims[1].support.truncate(1);
    Ok(claims)
}

pub(super) fn countered_claims() -> Result<
    Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    super::super::issue::PolicyLoadError,
> {
    let mut claims = winning_claims()?;
    claims[1].support.truncate(1);
    claims[0].counterexamples.push(evidence(70));
    Ok(claims)
}

pub(super) fn open_state(
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> neural_stream_memory_ir_policy_core::resolution::ConflictState {
    let mut retained_evidence: Vec<_> = claims
        .iter()
        .flat_map(|claim| claim.support.iter().chain(claim.counterexamples.iter()))
        .map(|fact| fact.identity)
        .collect();
    retained_evidence.sort();
    neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(
        neural_stream_memory_ir_policy_core::resolution::OpenState {
            conflict_identity: content(2),
            claims: vec![content(10), content(11)],
            evidence: retained_evidence,
        },
    )
}

pub(super) fn actor(
    capabilities: Vec<neural_stream_memory_ir_policy_core::resolution::ResolverCapability>,
) -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
    neural_stream_memory_ir_policy_core::resolution::ActorFacts {
        decision_identity: content(80),
        capabilities,
        observed_at: 100,
        valid_until: 100_000,
        model_recommendation: None,
    }
}

pub(super) struct RequestInput<'a> {
    pub policy: &'a neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    pub claims: &'a [neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
    pub state: &'a neural_stream_memory_ir_policy_core::resolution::ConflictState,
    pub actor: &'a neural_stream_memory_ir_policy_core::resolution::ActorFacts,
    pub current_time: i64,
    pub transition_byte: u8,
}

pub(super) fn decide(
    input: RequestInput<'_>,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::ConflictDecision,
    super::super::issue::PolicyLoadError,
> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(
            neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
                policy: input.policy,
                policy_identity: Some(input.policy.identity()),
                conflict_identity: content(2),
                prior_state: input.state,
                claims: input.claims,
                actor: input.actor,
                current_time: Some(input.current_time),
                transition_artifact_identity: content(input.transition_byte),
                event_identity: content(input.transition_byte.wrapping_add(1)),
            },
        )?,
    )
}

pub(super) fn resolved_state(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::ConflictState,
    super::super::issue::PolicyLoadError,
> {
    let state = open_state(claims);
    let actor = actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let decision = decide(RequestInput {
        policy,
        claims,
        state: &state,
        actor: &actor,
        current_time: 200,
        transition_byte: 90,
    })?;
    if let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) =
        decision
    {
        debug_assert!(!plan.effect.effect_observed);
        debug_assert!(matches!(
            &plan.next_state,
            neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(_)
        ));
        Ok(plan.next_state)
    } else {
        Err(super::super::issue::PolicyLoadError::Fixture)
    }
}
