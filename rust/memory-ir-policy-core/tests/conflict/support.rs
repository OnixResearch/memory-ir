pub(crate) const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn authority_text(
    value: &str,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::DomainText,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("authority", value)
}

fn scope_text(
    value: &str,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::DomainText,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("scope", value)
}

pub(crate) fn policy_with_identity(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    neural_stream_memory_ir_policy_core::resolution::PolicyError,
> {
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(
        neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
            identity,
            ..draft()?
        },
    )
}

pub(crate) fn draft() -> Result<
    neural_stream_memory_ir_policy_core::resolution::PolicyDraft,
    neural_stream_memory_ir_policy_core::resolution::PolicyError,
> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
            identity: content(1),
            source_scopes: vec![neural_stream_memory_ir_policy_core::resolution::SourceScope {
                authority: authority_text("research-observer")
                    .map_err(|_error| neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidSourceScopes)?,
                scope: scope_text("memory-evidence")
                    .map_err(|_error| neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidSourceScopes)?,
            }],
            max_age_seconds: 1_000,
            require_current_time: true,
            grouping: neural_stream_memory_ir_policy_core::resolution::ConflictGrouping::ExplicitConflictIdentity,
            equivalence: neural_stream_memory_ir_policy_core::resolution::ClaimEquivalence::ExactFamilyScopeAndContent,
            minimum_support: neural_stream_memory_ir_policy_core::resolution::SupportCount::from_count(2)?,
            counterexample_veto: true,
            resolver_capabilities: vec![
                neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
                neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
            ],
            abstain_on_equal_support: true,
            abstain_on_insufficient_support: true,
            reopen_on_evidence_retraction: true,
            reopen_on_support_invalidation: true,
            reopen_on_temporal_expiry: true,
            reopen_on_policy_drift: true,
            stable_ordering:
                neural_stream_memory_ir_policy_core::resolution::StableOrdering::ClaimContentBlake3Ascending,
        },
    )
}

pub(crate) fn policy() -> Result<
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    neural_stream_memory_ir_policy_core::resolution::PolicyError,
> {
    policy_with_identity(content(1))
}

pub(crate) const fn evidence(
    byte: u8,
) -> neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
    neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
        identity: content(byte),
        admitted: true,
        retracted: false,
        valid_until: Some(400),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FixtureCount(u8);

impl FixtureCount {
    pub(crate) const fn from_items(value: u8) -> Self {
        Self(value)
    }

    pub(crate) const fn items(self) -> u8 {
        self.0
    }
}

pub(crate) struct ClaimDraft {
    pub identity_byte: u8,
    pub supporting_evidence: FixtureCount,
    pub counterexamples: FixtureCount,
    pub confidence_ppm: u32,
    pub salience_ppm: u32,
}

pub(crate) fn claim(
    draft: ClaimDraft,
) -> Result<neural_stream_memory_ir_policy_core::resolution::ClaimFacts, &'static str> {
    let support: Vec<_> = (0..draft.supporting_evidence.items())
        .map(|index| evidence(draft.identity_byte.wrapping_add(20).wrapping_add(index)))
        .collect();
    let counterexamples: Vec<_> = (0..draft.counterexamples.items())
        .map(|index| evidence(draft.identity_byte.wrapping_add(60).wrapping_add(index)))
        .collect();
    debug_assert_eq!(
        support.len(),
        usize::from(draft.supporting_evidence.items())
    );
    debug_assert_eq!(
        counterexamples.len(),
        usize::from(draft.counterexamples.items())
    );
    Ok(
        neural_stream_memory_ir_policy_core::resolution::ClaimFacts {
            identity: content(draft.identity_byte),
            family:
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            source_authority: authority_text("research-observer")
                .map_err(|_error| "authority text must validate")?,
            source_scope: scope_text("memory-evidence")
                .map_err(|_error| "scope text must validate")?,
            confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
                draft.confidence_ppm,
            )
            .map_err(|_error| "confidence must validate")?,
            salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(
                draft.salience_ppm,
            )
            .map_err(|_error| "salience must validate")?,
            recorded_at: 100,
            valid_until: Some(500),
            support,
            counterexamples,
        },
    )
}

pub(crate) struct ClaimPair {
    pub left_artifacts: u8,
    pub right_artifacts: u8,
}

pub(crate) fn claims(
    support: ClaimPair,
) -> Result<Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>, &'static str> {
    Ok(vec![
        claim(ClaimDraft {
            identity_byte: 10,
            supporting_evidence: FixtureCount::from_items(support.left_artifacts),
            counterexamples: FixtureCount::from_items(0),
            confidence_ppm: 100_000,
            salience_ppm: 1,
        })?,
        claim(ClaimDraft {
            identity_byte: 11,
            supporting_evidence: FixtureCount::from_items(support.right_artifacts),
            counterexamples: FixtureCount::from_items(0),
            confidence_ppm: 1_000_000,
            salience_ppm: 1_000_000,
        })?,
    ])
}

pub(crate) fn open_state(
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> neural_stream_memory_ir_policy_core::resolution::ConflictState {
    let mut evidence: Vec<_> = claims
        .iter()
        .flat_map(|claim| claim.support.iter().chain(claim.counterexamples.iter()))
        .map(|fact| fact.identity)
        .collect();
    evidence.sort();
    neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(
        neural_stream_memory_ir_policy_core::resolution::OpenState {
            conflict_identity: content(2),
            claims: claims.iter().map(|claim| claim.identity).collect(),
            evidence,
        },
    )
}

pub(crate) fn actor(
    capabilities: Vec<neural_stream_memory_ir_policy_core::resolution::ResolverCapability>,
) -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
    neural_stream_memory_ir_policy_core::resolution::ActorFacts {
        decision_identity: content(80),
        capabilities,
        observed_at: 100,
        valid_until: 1_000,
        model_recommendation: None,
    }
}
