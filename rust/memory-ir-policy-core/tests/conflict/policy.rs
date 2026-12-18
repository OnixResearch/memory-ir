mod support;

#[derive(Debug)]
enum TestError {
    Policy,
    Fixture,
    UnexpectedDecision,
}

impl From<neural_stream_memory_ir_policy_core::resolution::PolicyError> for TestError {
    fn from(_value: neural_stream_memory_ir_policy_core::resolution::PolicyError) -> Self {
        Self::Policy
    }
}

impl From<&'static str> for TestError {
    fn from(_value: &'static str) -> Self {
        Self::Fixture
    }
}

type TestResult = Result<(), TestError>;

macro_rules! decide {
    ($policy:expr, $claims:expr, $state:expr, $actor:expr, $time:expr, $byte:expr) => {{
        let transition_byte: u8 = $byte;
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(
            neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
                policy: $policy,
                policy_identity: Some($policy.identity()),
                conflict_identity: support::content(2),
                prior_state: $state,
                claims: $claims,
                actor: $actor,
                current_time: Some($time),
                transition_artifact_identity: support::content(transition_byte),
                event_identity: support::content(transition_byte.wrapping_add(1)),
            },
        )
    }};
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn policy_validation_rejects_unsafe_temporal_and_abstention_rules() -> TestResult {
    let policy = support::policy()?;
    assert_eq!(policy.identity(), support::content(1));
    assert_eq!(policy.minimum_support().count(), 2);
    assert_eq!(
        neural_stream_memory_ir_policy_core::resolution::SupportCount::from_count(0),
        Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidSupportBound)
    );
    assert_eq!(policy.source_scopes().len(), 1);
    assert_eq!(
        policy.grouping(),
        neural_stream_memory_ir_policy_core::resolution::ConflictGrouping::ExplicitConflictIdentity
    );
    assert_eq!(
        policy.equivalence(),
        neural_stream_memory_ir_policy_core::resolution::ClaimEquivalence::ExactFamilyScopeAndContent
    );
    let scope = policy.source_scopes()[0].clone();
    let invalid = neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
        identity: support::content(9),
        source_scopes: vec![scope],
        max_age_seconds: 0,
        require_current_time: true,
        grouping:
            neural_stream_memory_ir_policy_core::resolution::ConflictGrouping::ExplicitConflictIdentity,
        equivalence:
            neural_stream_memory_ir_policy_core::resolution::ClaimEquivalence::ExactFamilyScopeAndContent,
        minimum_support: neural_stream_memory_ir_policy_core::resolution::SupportCount::from_count(2)?,
        counterexample_veto: true,
        resolver_capabilities: vec![
            neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
            neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
        ],
        abstain_on_equal_support: false,
        abstain_on_insufficient_support: true,
        reopen_on_evidence_retraction: true,
        reopen_on_support_invalidation: true,
        reopen_on_temporal_expiry: true,
        reopen_on_policy_drift: true,
        stable_ordering:
            neural_stream_memory_ir_policy_core::resolution::StableOrdering::ClaimContentBlake3Ascending,
    };
    assert_eq!(
        neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(invalid),
        Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidTemporalBound)
    );
    Ok(())
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn support_resolves_while_confidence_salience_and_model_choice_do_not() -> TestResult {
    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 2,
    })?;
    let state = support::open_state(&claims);
    let mut actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    actor.model_recommendation = Some(support::content(11));
    let decision = decide!(&policy, &claims, &state, &actor, 200, 90)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) = decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    assert_eq!(plan.effect.retained_claims.len(), 2);
    assert_eq!(plan.effect.retained_evidence.len(), 3);
    assert_eq!(
        plan.effect.authority_decision_identity,
        support::content(80)
    );
    assert!(!plan.effect.effect_observed);
    assert!(matches!(
        plan.next_state,
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(_)
    ));
    Ok(())
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn equal_insufficient_and_counterexample_cases_abstain() -> TestResult {
    let policy = support::policy()?;
    let actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let equal = support::claims(support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 2,
    })?;
    let equal_state = support::open_state(&equal);
    let equal_decision = decide!(&policy, &equal, &equal_state, &actor, 200, 90)?;
    assert!(matches!(
        equal_decision,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(
            neural_stream_memory_ir_policy_core::resolution::TransitionPlan {
                next_state: neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(
                    neural_stream_memory_ir_policy_core::resolution::AbstentionState {
                        reason:
                            neural_stream_memory_ir_policy_core::resolution::AbstentionReason::EqualSupport,
                        ..
                    }
                ),
                ..
            }
        )
    ));

    let insufficient = support::claims(support::ClaimPair {
        left_artifacts: 1,
        right_artifacts: 1,
    })?;
    let insufficient_state = support::open_state(&insufficient);
    let insufficient_decision =
        decide!(&policy, &insufficient, &insufficient_state, &actor, 200, 92)?;
    assert!(matches!(
        insufficient_decision,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(_)
    ));

    let mut countered = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    countered[0].counterexamples.push(support::evidence(99));
    let countered_state = support::open_state(&countered);
    let countered_decision = decide!(&policy, &countered, &countered_state, &actor, 200, 94)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(plan) =
        countered_decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert!(matches!(
        plan.next_state,
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(
            neural_stream_memory_ir_policy_core::resolution::AbstentionState {
                reason:
                    neural_stream_memory_ir_policy_core::resolution::AbstentionReason::CounterexampleVeto,
                ..
            }
        )
    ));

    // Only a current counterexample vetoes, and only while the policy asks for it.
    let mut withdrawn = countered.clone();
    withdrawn[0].counterexamples[0].retracted = true;
    let withdrawn_decision = decide!(&policy, &withdrawn, &countered_state, &actor, 200, 96)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) =
        withdrawn_decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));

    let lenient = neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(
        neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
            counterexample_veto: false,
            ..support::draft()?
        },
    )?;
    let lenient_decision = decide!(&lenient, &countered, &countered_state, &actor, 200, 96)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) =
        lenient_decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    Ok(())
}

// A counterexample veto is the abstention reason only when it removed a claim
// that otherwise met the minimum support. A countered claim with too little
// valid support was never a candidate, so with no other candidate the
// conflict abstains for insufficient support.
#[test]
fn a_veto_is_reported_only_for_an_otherwise_supported_claim() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        AbstentionReason, ClaimFacts, ConflictDecision, ConflictState, ResolverCapability,
    };

    let policy = support::policy()?;
    let actor = support::actor(vec![ResolverCapability::Resolve]);
    let reason = |claims: &Vec<ClaimFacts>| -> Result<AbstentionReason, TestError> {
        let ConflictDecision::Abstain(plan) = decide!(
            &policy,
            claims,
            &support::open_state(claims),
            &actor,
            200,
            90
        )?
        else {
            return Err(TestError::UnexpectedDecision);
        };
        let ConflictState::Abstained(abstention) = plan.next_state else {
            return Err(TestError::UnexpectedDecision);
        };
        Ok(abstention.reason)
    };
    // Supports per claim, with a current counterexample on the claims named.
    let countered = |left: u8, right: u8, counter: &[usize]| {
        let mut claims = support::claims(support::ClaimPair {
            left_artifacts: left,
            right_artifacts: right,
        })?;
        for (offset, index) in counter.iter().enumerate() {
            let byte = 99_u8.wrapping_sub(u8::try_from(offset).map_err(|_| "offset")?);
            claims[*index].counterexamples.push(support::evidence(byte));
        }
        Ok::<_, TestError>(claims)
    };

    // One support each, below the minimum of two.
    assert_eq!(
        reason(&countered(1, 1, &[])?)?,
        AbstentionReason::InsufficientSupport
    );
    for (left, right, counter) in [(1, 1, &[0][..]), (0, 1, &[0]), (1, 1, &[0, 1])] {
        assert_eq!(
            reason(&countered(left, right, counter)?)?,
            AbstentionReason::InsufficientSupport,
            "{left} against {right}, countered {counter:?}"
        );
    }
    // Two supports, one of them retracted, are one valid support.
    let mut withdrawn = countered(2, 1, &[0])?;
    withdrawn[0].support[0].retracted = true;
    assert_eq!(reason(&withdrawn)?, AbstentionReason::InsufficientSupport);

    // A countered claim at or above the minimum is vetoed, also when the other
    // claim is countered below it.
    for (left, right, counter) in [(2, 1, &[0][..]), (3, 1, &[0]), (3, 1, &[0, 1])] {
        assert_eq!(
            reason(&countered(left, right, counter)?)?,
            AbstentionReason::CounterexampleVeto,
            "{left} against {right}, countered {counter:?}"
        );
    }
    Ok(())
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn missing_or_expired_authority_keeps_model_recommendation_advisory() -> TestResult {
    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let state = support::open_state(&claims);
    let mut model_only = support::actor(Vec::new());
    model_only.model_recommendation = Some(support::content(10));
    let decision = decide!(&policy, &claims, &state, &model_only, 200, 90)?;
    assert_eq!(
        decision,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::KeepOpen(
            neural_stream_memory_ir_policy_core::resolution::KeepOpenDecision {
                reason: neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ResolverAuthorityRequired,
                use_excluded: true,
            }
        )
    );
    let mut expired = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    expired.valid_until = 150;
    let expired_decision = decide!(&policy, &claims, &state, &expired, 200, 92)?;
    assert!(matches!(
        expired_decision,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::KeepOpen(_)
    ));
    Ok(())
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn expired_support_evidence_does_not_cap_resolution_validity() -> TestResult {
    let policy = support::policy()?;
    let mut claims = support::claims(support::ClaimPair {
        left_artifacts: 4,
        right_artifacts: 1,
    })?;
    claims[0].support[3].valid_until = Some(150);
    let state = support::open_state(&claims);
    let actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let decision = decide!(&policy, &claims, &state, &actor, 200, 90)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) = decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.retained_evidence.len(), 4);
    let neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(resolution) =
        plan.next_state
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(resolution.evidence.len(), 3);
    assert_eq!(resolution.valid_until, 400);

    // The claim's own validity caps the resolution before any evidence does.
    claims[0].valid_until = Some(300);
    let state = support::open_state(&claims);
    let decision = decide!(&policy, &claims, &state, &actor, 200, 90)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) = decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(resolution) =
        plan.next_state
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(resolution.valid_until, 300);
    Ok(())
}

// A resolution is valid only while its selected claim is within the policy's
// maximum age, so its validity bound is never later than the instant the claim
// becomes too old: the resolution stays current until just before its bound
// and reopens for expiry at it. An age bound past the last representable
// instant bounds nothing.
#[test]
fn a_resolution_expires_when_its_claim_outgrows_the_maximum_age() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        ClaimFacts, ConflictDecision, ConflictState, KeepOpenDecision, KeepOpenReason,
        ReopenReason, ResolutionState, ResolverCapability,
    };

    let policy = support::policy()?;
    let mut actor = support::actor(vec![
        ResolverCapability::Resolve,
        ResolverCapability::Reopen,
    ]);
    actor.valid_until = i64::MAX;
    let resolve = |claims: &Vec<ClaimFacts>, time: i64| -> Result<ResolutionState, TestError> {
        let ConflictDecision::Resolve(plan) = decide!(
            &policy,
            claims,
            &support::open_state(claims),
            &actor,
            time,
            90
        )?
        else {
            return Err(TestError::UnexpectedDecision);
        };
        let ConflictState::Resolved(resolution) = plan.next_state else {
            return Err(TestError::UnexpectedDecision);
        };
        Ok(resolution)
    };
    let recorded = |at: i64| -> Result<Vec<ClaimFacts>, TestError> {
        let mut claims = support::claims(support::ClaimPair {
            left_artifacts: 3,
            right_artifacts: 1,
        })?;
        for claim in &mut claims {
            claim.recorded_at = at;
        }
        Ok(claims)
    };

    // Decided at 200 under a maximum age of 1000, with support expiring at 400
    // and the claims at 500: claims recorded at -700 or -800 outgrow the
    // maximum age at 301 or 201, before their support expires.
    for (at, valid_until) in [(100, 400), (-500, 400), (-700, 301), (-800, 201)] {
        let claims = recorded(at)?;
        let resolution = resolve(&claims, 200)?;
        assert_eq!(resolution.valid_until, valid_until, "recorded at {at}");
        let prior = ConflictState::Resolved(resolution);
        assert_eq!(
            decide!(&policy, &claims, &prior, &actor, valid_until - 1, 92)?,
            ConflictDecision::KeepOpen(KeepOpenDecision {
                reason: KeepOpenReason::ResolutionStillCurrent,
                use_excluded: false,
            }),
            "recorded at {at}, just before the bound"
        );
        let ConflictDecision::Reopen(plan) =
            decide!(&policy, &claims, &prior, &actor, valid_until, 92)?
        else {
            return Err(TestError::UnexpectedDecision);
        };
        let ConflictState::Reopened(reopened) = plan.next_state else {
            return Err(TestError::UnexpectedDecision);
        };
        assert_eq!(
            reopened.reasons,
            [ReopenReason::TemporalExpiry],
            "recorded at {at}, at the bound"
        );
    }

    // Decided at the decision instant it was recorded, with nothing else
    // expiring, the policy bound is the last representable instant.
    let late = i64::MAX - 1_000;
    let mut unbounded = recorded(late)?;
    for claim in &mut unbounded {
        claim.valid_until = None;
        for fact in &mut claim.support {
            fact.valid_until = None;
        }
    }
    assert_eq!(resolve(&unbounded, late)?.valid_until, i64::MAX);
    Ok(())
}

// A resolution's validity starts at the current time plus the policy's maximum
// age. When that bound is unrepresentable, any decision with a supported
// candidate is refused, even a tie that would abstain; with no supported
// candidate there is no bound to compute and the policy abstains.
#[test]
fn an_unrepresentable_validity_bound_refuses_every_supported_decision() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        AbstentionReason, ClaimFacts, ConflictDecision, ConflictState, PolicyError,
        ResolverCapability,
    };

    let policy = support::policy()?;
    let late = i64::MAX - 10;
    let at_late = |left: u8, right: u8| -> Result<Vec<ClaimFacts>, &'static str> {
        let mut claims = support::claims(support::ClaimPair {
            left_artifacts: left,
            right_artifacts: right,
        })?;
        for claim in &mut claims {
            claim.recorded_at = late - 1;
            claim.valid_until = None;
            for fact in &mut claim.support {
                fact.valid_until = None;
            }
        }
        Ok(claims)
    };
    let mut actor = support::actor(vec![ResolverCapability::Resolve]);
    actor.valid_until = i64::MAX;
    for (left, right) in [(3, 1), (2, 2)] {
        let claims = at_late(left, right)?;
        assert_eq!(
            decide!(
                &policy,
                &claims,
                &support::open_state(&claims),
                &actor,
                late,
                90
            ),
            Err(PolicyError::TemporalOverflow),
            "{left} against {right}"
        );
    }
    let unsupported = at_late(1, 1)?;
    let ConflictDecision::Abstain(plan) = decide!(
        &policy,
        &unsupported,
        &support::open_state(&unsupported),
        &actor,
        late,
        90
    )?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Abstained(state) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(state.reason, AbstentionReason::InsufficientSupport);
    Ok(())
}

// Policy admission bounds the scope list, the temporal age and the support count at
// both ends, refuses duplicates, and requires every decision safeguard, every
// reopening trigger and exactly the resolve and reopen capabilities.
#[test]
fn policy_admission_bounds_scopes_time_safeguards_and_capabilities() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        MemoryPolicy, PolicyDraft, PolicyError, ResolverCapability, SourceScope, SupportCount,
    };

    let expect = |draft: PolicyDraft, expected: PolicyError| {
        assert_eq!(MemoryPolicy::admit(draft), Err(expected));
    };
    let base = || crate::support::draft().unwrap();

    let mut no_scopes = base();
    no_scopes.source_scopes.clear();
    expect(no_scopes, PolicyError::InvalidSourceScopes);

    let mut many_scopes = base();
    let scope = many_scopes.source_scopes[0].clone();
    many_scopes.source_scopes = vec![scope; 65];
    expect(many_scopes, PolicyError::InvalidSourceScopes);

    let mut widest_scopes = base();
    let authority = widest_scopes.source_scopes[0].authority.clone();
    widest_scopes.source_scopes = (0..64)
        .map(|index| SourceScope {
            authority: authority.clone(),
            scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "scope",
                format!("memory-evidence-{index}"),
            )
            .unwrap(),
        })
        .collect();
    assert_eq!(
        MemoryPolicy::admit(widest_scopes).map(|policy| policy.source_scopes().len()),
        Ok(64)
    );

    let mut zero_age = base();
    zero_age.max_age_seconds = 0;
    expect(zero_age, PolicyError::InvalidTemporalBound);

    let mut long_age = base();
    long_age.max_age_seconds = 31_536_001;
    expect(long_age, PolicyError::InvalidTemporalBound);

    let mut oldest_age = base();
    oldest_age.max_age_seconds = 31_536_000;
    assert_eq!(
        MemoryPolicy::admit(oldest_age).map(|policy| policy.max_age_seconds()),
        Ok(31_536_000)
    );

    assert_eq!(
        SupportCount::from_count(64).map(SupportCount::count),
        Ok(64)
    );
    assert_eq!(
        SupportCount::from_count(65),
        Err(PolicyError::InvalidSupportBound)
    );

    let mut duplicated = base();
    let repeated = duplicated.source_scopes[0].clone();
    duplicated.source_scopes.push(repeated);
    expect(duplicated, PolicyError::DuplicatePolicyValue);

    let safeguards: [fn(&mut PolicyDraft); 3] = [
        |draft| draft.require_current_time = false,
        |draft| draft.abstain_on_equal_support = false,
        |draft| draft.abstain_on_insufficient_support = false,
    ];
    for weaken in safeguards {
        let mut draft = base();
        weaken(&mut draft);
        expect(draft, PolicyError::UnsafeDecisionPolicy);
    }

    let triggers: [fn(&mut PolicyDraft); 4] = [
        |draft| draft.reopen_on_evidence_retraction = false,
        |draft| draft.reopen_on_support_invalidation = false,
        |draft| draft.reopen_on_temporal_expiry = false,
        |draft| draft.reopen_on_policy_drift = false,
    ];
    for weaken in triggers {
        let mut draft = base();
        weaken(&mut draft);
        expect(draft, PolicyError::UnsafeReopeningPolicy);
    }

    for capabilities in [
        vec![],
        vec![ResolverCapability::Resolve],
        vec![ResolverCapability::Reopen],
        vec![
            ResolverCapability::Resolve,
            ResolverCapability::Reopen,
            ResolverCapability::Resolve,
        ],
    ] {
        let mut draft = base();
        draft.resolver_capabilities = capabilities;
        expect(draft, PolicyError::InvalidResolverCapabilities);
    }
    Ok(())
}

// A conflict needs at least two claims, at most sixty-four, unique claim
// identities, and claim-family artifacts.
#[test]
fn conflict_claims_are_bounded_and_typed() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::PolicyError;

    let policy = crate::support::policy()?;
    let claims = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 2,
    })?;
    let actor = crate::support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let decide = |offered: Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
                  state: neural_stream_memory_ir_policy_core::resolution::ConflictState|
     -> Result<(), PolicyError> {
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(
            neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
                policy: &policy,
                policy_identity: Some(policy.identity()),
                conflict_identity: crate::support::content(2),
                prior_state: &state,
                claims: &offered,
                actor: &actor,
                current_time: Some(200),
                transition_artifact_identity: crate::support::content(90),
                event_identity: crate::support::content(91),
            },
        )
        .map(|_decision| ())
    };
    let decide_with_ids =
        |state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
         transition_artifact_identity,
         event_identity| {
            neural_stream_memory_ir_policy_core::resolution::decide_conflict(
                neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
                    policy: &policy,
                    policy_identity: Some(policy.identity()),
                    conflict_identity: crate::support::content(2),
                    prior_state: state,
                    claims: &claims,
                    actor: &actor,
                    current_time: Some(200),
                    transition_artifact_identity,
                    event_identity,
                },
            )
        };

    let open = crate::support::open_state(&claims);
    assert_eq!(
        decide_with_ids(
            &open,
            crate::support::content(90),
            crate::support::content(2)
        ),
        Err(PolicyError::TransitionIdentityConflict)
    );
    assert_eq!(
        decide_with_ids(
            &open,
            crate::support::content(90),
            crate::support::content(90)
        ),
        Err(PolicyError::TransitionIdentityConflict)
    );
    assert_eq!(
        decide_with_ids(
            &open,
            crate::support::content(10),
            crate::support::content(91)
        ),
        Err(PolicyError::TransitionIdentityConflict)
    );
    let prior_transition = neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(
        neural_stream_memory_ir_policy_core::resolution::ResolutionState {
            artifact_identity: crate::support::content(90),
            conflict_identity: crate::support::content(2),
            selected_claim: claims[0].identity,
            claims: claims.iter().map(|claim| claim.identity).collect(),
            evidence: claims
                .iter()
                .flat_map(|claim| claim.support.iter().chain(claim.counterexamples.iter()))
                .map(|fact| fact.identity)
                .collect(),
            policy_identity: policy.identity(),
            valid_until: 500,
        },
    );
    assert_eq!(
        decide_with_ids(
            &prior_transition,
            crate::support::content(90),
            crate::support::content(91),
        ),
        Err(PolicyError::TransitionIdentityConflict)
    );

    let single = vec![claims[0].clone()];
    assert_eq!(
        decide(single.clone(), crate::support::open_state(&single)),
        Err(PolicyError::InvalidClaims)
    );

    let mut crowded = claims.clone();
    for index in 0..63_u8 {
        let mut extra = claims[0].clone();
        extra.identity = crate::support::content(index.wrapping_add(100));
        crowded.push(extra);
    }
    assert_eq!(crowded.len(), 65, "fixture must exceed the claim bound");
    assert_eq!(
        decide(crowded.clone(), crate::support::open_state(&crowded)),
        Err(PolicyError::InvalidClaims)
    );

    let mut widest = claims.clone();
    for index in 0..62_u8 {
        let mut extra = claims[0].clone();
        extra.identity = crate::support::content(index.wrapping_add(100));
        extra.support.clear();
        widest.push(extra);
    }
    assert_eq!(widest.len(), 64, "fixture must reach the claim bound");
    assert_eq!(
        decide(widest.clone(), crate::support::open_state(&widest)),
        Ok(())
    );

    let mut verified_claims = claims.clone();
    verified_claims[0].family =
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim;
    assert_eq!(
        decide(
            verified_claims.clone(),
            crate::support::open_state(&verified_claims)
        ),
        Ok(())
    );

    let mut duplicated = claims.clone();
    duplicated[1].identity = duplicated[0].identity;
    assert_eq!(
        decide(duplicated.clone(), crate::support::open_state(&duplicated)),
        Err(PolicyError::InvalidClaims)
    );

    let mut wrong_family = claims.clone();
    wrong_family[0].family =
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode;
    assert_eq!(
        decide(
            wrong_family.clone(),
            crate::support::open_state(&wrong_family)
        ),
        Err(PolicyError::InvalidClaims)
    );
    Ok(())
}

// A new transition and its event name new artifacts. Neither may be the other,
// or any identity the request already binds: the conflict, a claim, a support
// or counterexample entry of any claim, current or not, the policy, the
// authority decision, the prior state's transition artifact, the policy and
// evidence the prior state records, or the resolution a reopened prior state
// excluded.
#[test]
fn new_transition_and_event_identities_are_fresh() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, AbstentionReason, AbstentionState, ClaimFacts, ConflictDecision,
        ConflictRequest, ConflictState, KeepOpenDecision, KeepOpenReason, MemoryPolicy,
        PolicyError, ReopenReason, ResolverCapability, TransitionPlan,
    };

    let policy = crate::support::policy()?;
    let actor = crate::support::actor(vec![
        ResolverCapability::Resolve,
        ResolverCapability::Reopen,
    ]);
    // The left claim has three current supports and a retracted one; the right
    // claim shares one support and a current counterexample vetoes it.
    let mut claims = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let mut withdrawn = crate::support::evidence(33);
    withdrawn.retracted = true;
    claims[0].support.push(withdrawn);
    claims[1].counterexamples.push(crate::support::evidence(71));
    let decide = |state: &ConflictState, claims: &Vec<ClaimFacts>, transition: u8, event: u8| {
        decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: state,
            claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(transition),
            event_identity: crate::support::content(event),
        })
    };
    let selected = |decision| match decision {
        ConflictDecision::Resolve(plan) => Ok(plan.effect.selected_claim),
        _other => Err(TestError::UnexpectedDecision),
    };

    let open = crate::support::open_state(&claims);
    let ConflictDecision::Resolve(plan) = decide(&open, &claims, 90, 91)? else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.selected_claim,
        Some(crate::support::content(10))
    );
    // The conflict, both claims, every evidence entry, the policy and the
    // authority decision.
    for bound in [2, 10, 11, 30, 31, 32, 33, 71, 1, 80] {
        assert_eq!(
            decide(&open, &claims, bound, 91),
            Err(PolicyError::TransitionIdentityConflict),
            "transition {bound}"
        );
        assert_eq!(
            decide(&open, &claims, 90, bound),
            Err(PolicyError::TransitionIdentityConflict),
            "event {bound}"
        );
    }
    assert_eq!(
        decide(&open, &claims, 90, 90),
        Err(PolicyError::TransitionIdentityConflict)
    );

    // A prior resolution, abstention or reopening binds its own artifact, and a
    // reopening also binds the resolution it excluded.
    let resolved = plan.next_state;
    let mut retracted = claims.clone();
    retracted[0].support[0].retracted = true;
    let ConflictDecision::Reopen(reopening) = decide(&resolved, &retracted, 92, 93)? else {
        return Err(TestError::UnexpectedDecision);
    };
    let reopened = reopening.next_state;
    let abstained = ConflictState::Abstained(AbstentionState {
        artifact_identity: crate::support::content(95),
        conflict_identity: crate::support::content(2),
        claims: vec![crate::support::content(10), crate::support::content(11)],
        evidence: Vec::new(),
        policy_identity: policy.identity(),
        reason: AbstentionReason::InsufficientSupport,
    });
    assert_eq!(
        decide(&resolved, &claims, 96, 97)?,
        ConflictDecision::KeepOpen(KeepOpenDecision {
            reason: KeepOpenReason::ResolutionStillCurrent,
            use_excluded: false,
        })
    );
    assert_eq!(
        selected(decide(&abstained, &claims, 96, 97)?)?,
        Some(crate::support::content(10))
    );
    assert_eq!(
        selected(decide(&reopened, &retracted, 96, 97)?)?,
        Some(crate::support::content(10))
    );
    for (prior, current, taken) in [
        (&resolved, &claims, &[90][..]),
        (&abstained, &claims, &[95]),
        (&reopened, &retracted, &[92, 90]),
    ] {
        for identity in taken {
            assert_eq!(
                decide(prior, current, *identity, 97),
                Err(PolicyError::TransitionIdentityConflict),
                "transition {identity}"
            );
            assert_eq!(
                decide(prior, current, 96, *identity),
                Err(PolicyError::TransitionIdentityConflict),
                "event {identity}"
            );
        }
    }

    // A prior state also binds what only it records: the policy it was
    // decided under, and the evidence it lists, which no current claim may
    // list any more.
    let drifted = crate::support::policy_with_identity(crate::support::content(3))?;
    let decide_under = |policy: &MemoryPolicy, state: &ConflictState, transition: u8, event: u8| {
        decide_conflict(ConflictRequest {
            policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: state,
            claims: &claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(transition),
            event_identity: crate::support::content(event),
        })
    };
    let reasons = |decision| match decision {
        ConflictDecision::Reopen(TransitionPlan {
            next_state: ConflictState::Reopened(state),
            ..
        }) => Ok(state.reasons),
        _other => Err(TestError::UnexpectedDecision),
    };
    let with_evidence = |state: &ConflictState, byte: u8| {
        let mut state = state.clone();
        let listed = match &mut state {
            ConflictState::Open(state) => &mut state.evidence,
            ConflictState::Resolved(state) => &mut state.evidence,
            ConflictState::Abstained(state) => &mut state.evidence,
            ConflictState::Reopened(state) => &mut state.evidence,
        };
        listed.push(crate::support::content(byte));
        state
    };

    // Policy 1 decided the prior states and policy 3 decides now.
    assert_eq!(
        reasons(decide_under(&drifted, &resolved, 96, 97)?)?,
        [ReopenReason::PolicyDrift]
    );
    for prior in [&abstained, &reopened] {
        assert_eq!(
            selected(decide_under(&drifted, prior, 96, 97)?)?,
            Some(crate::support::content(10))
        );
    }
    for prior in [&resolved, &abstained, &reopened] {
        assert_eq!(
            decide_under(&drifted, prior, 1, 97),
            Err(PolicyError::TransitionIdentityConflict),
            "transition 1"
        );
        assert_eq!(
            decide_under(&drifted, prior, 96, 1),
            Err(PolicyError::TransitionIdentityConflict),
            "event 1"
        );
    }

    // The resolution recorded support 30, which no claim lists any more.
    let mut dropped = claims.clone();
    dropped[0]
        .support
        .retain(|fact| fact.identity != crate::support::content(30));
    assert_eq!(
        reasons(decide(&resolved, &dropped, 96, 97)?)?,
        [ReopenReason::SupportInvalidated]
    );
    assert_eq!(
        decide(&resolved, &dropped, 30, 97),
        Err(PolicyError::TransitionIdentityConflict)
    );
    assert_eq!(
        decide(&resolved, &dropped, 96, 30),
        Err(PolicyError::TransitionIdentityConflict)
    );

    // Every prior state's evidence list binds, here an entry 77 no claim lists.
    assert_eq!(
        selected(decide(&with_evidence(&open, 77), &claims, 96, 97)?)?,
        Some(crate::support::content(10))
    );
    assert_eq!(
        reasons(decide(&with_evidence(&resolved, 77), &claims, 96, 97)?)?,
        [ReopenReason::SupportInvalidated]
    );
    for prior in [&abstained, &reopened] {
        assert_eq!(
            selected(decide(&with_evidence(prior, 77), &claims, 96, 97)?)?,
            Some(crate::support::content(10))
        );
    }
    for prior in [&open, &resolved, &abstained, &reopened] {
        let listing = with_evidence(prior, 77);
        assert_eq!(
            decide(&listing, &claims, 77, 97),
            Err(PolicyError::TransitionIdentityConflict),
            "transition 77"
        );
        assert_eq!(
            decide(&listing, &claims, 96, 77),
            Err(PolicyError::TransitionIdentityConflict),
            "event 77"
        );
    }
    Ok(())
}

// A prior resolution, abstention or reopening was planned by an earlier
// decision, which never names its artifact after the conflict, one of the
// claims, the policy it decides under, or the authority decision. The conflict
// and its claims never change over the conflict's life, and a later policy or
// authority decision can share an earlier artifact's identity only by being
// those same bytes. A prior state whose artifact identity is the conflict, a
// claim, the current policy, the policy the prior state records, or the
// authority decision is refused, whatever the decision would otherwise be.
#[test]
fn a_prior_artifact_may_not_name_the_conflict_or_a_claim() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, AbstentionReason, AbstentionState, ClaimFacts, ConflictDecision,
        ConflictRequest, ConflictState, KeepOpenDecision, KeepOpenReason, PolicyError,
        ReopenReason, ReopenedState, ResolverCapability, TransitionPlan,
    };

    let policy = crate::support::policy()?;
    let actor = crate::support::actor(vec![
        ResolverCapability::Resolve,
        ResolverCapability::Reopen,
    ]);
    let claims = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let mut retracted = claims.clone();
    retracted[0].support[0].retracted = true;
    let decide = |state: &ConflictState, claims: &Vec<ClaimFacts>| {
        decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: state,
            claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(96),
            event_identity: crate::support::content(97),
        })
    };
    let ConflictDecision::Resolve(plan) = decide_conflict(ConflictRequest {
        policy: &policy,
        policy_identity: Some(policy.identity()),
        conflict_identity: crate::support::content(2),
        prior_state: &crate::support::open_state(&claims),
        claims: &claims,
        actor: &actor,
        current_time: Some(200),
        transition_artifact_identity: crate::support::content(90),
        event_identity: crate::support::content(91),
    })?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Resolved(resolution) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    let identities = vec![crate::support::content(10), crate::support::content(11)];
    let resolved = |artifact: u8| {
        ConflictState::Resolved(
            neural_stream_memory_ir_policy_core::resolution::ResolutionState {
                artifact_identity: crate::support::content(artifact),
                ..resolution.clone()
            },
        )
    };
    let abstained = |artifact: u8| {
        ConflictState::Abstained(AbstentionState {
            artifact_identity: crate::support::content(artifact),
            conflict_identity: crate::support::content(2),
            claims: identities.clone(),
            evidence: Vec::new(),
            policy_identity: policy.identity(),
            reason: AbstentionReason::InsufficientSupport,
        })
    };
    let reopened = |artifact: u8| {
        ConflictState::Reopened(ReopenedState {
            artifact_identity: crate::support::content(artifact),
            conflict_identity: crate::support::content(2),
            prior_resolution: crate::support::content(90),
            claims: identities.clone(),
            evidence: Vec::new(),
            policy_identity: policy.identity(),
            reasons: vec![ReopenReason::EvidenceRetracted],
        })
    };

    // With their own artifacts the prior states decide as usual.
    assert_eq!(
        decide(&resolved(90), &claims)?,
        ConflictDecision::KeepOpen(KeepOpenDecision {
            reason: KeepOpenReason::ResolutionStillCurrent,
            use_excluded: false,
        })
    );
    assert!(matches!(
        decide(&resolved(90), &retracted)?,
        ConflictDecision::Reopen(_)
    ));
    for prior in [abstained(95), reopened(92)] {
        let ConflictDecision::Resolve(plan) = decide(&prior, &claims)? else {
            return Err(TestError::UnexpectedDecision);
        };
        assert_eq!(
            plan.effect.selected_claim,
            Some(crate::support::content(10))
        );
    }

    // The conflict, the selected claim, the other claim, the policy, or the
    // authority decision as the artifact.
    for artifact in [2, 10, 11, 1, 80] {
        for (kind, prior) in [
            ("resolution", resolved(artifact)),
            ("abstention", abstained(artifact)),
            ("reopening", reopened(artifact)),
        ] {
            for current in [&claims, &retracted] {
                assert_eq!(
                    decide(&prior, current),
                    Err(PolicyError::TransitionIdentityConflict),
                    "{kind} {artifact}, support 30 retracted: {}",
                    current[0].support[0].retracted
                );
            }
        }
    }

    // Policy 3 decided the prior states and policy 1 decides now: they reopen
    // for the drift or resolve, but not when named after policy 3 or policy 1.
    let recorded_under = |mut state: ConflictState| {
        let policy_identity = match &mut state {
            ConflictState::Resolved(state) => &mut state.policy_identity,
            ConflictState::Abstained(state) => &mut state.policy_identity,
            ConflictState::Reopened(state) => &mut state.policy_identity,
            ConflictState::Open(_) => return Err(TestError::UnexpectedDecision),
        };
        *policy_identity = crate::support::content(3);
        Ok(state)
    };
    let ConflictDecision::Reopen(TransitionPlan {
        next_state: ConflictState::Reopened(reopening),
        ..
    }) = decide(&recorded_under(resolved(90))?, &claims)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(reopening.reasons, [ReopenReason::PolicyDrift]);
    for prior in [abstained(95), reopened(92)] {
        let ConflictDecision::Resolve(plan) = decide(&recorded_under(prior)?, &claims)? else {
            return Err(TestError::UnexpectedDecision);
        };
        assert_eq!(
            plan.effect.selected_claim,
            Some(crate::support::content(10))
        );
    }
    for artifact in [3, 1] {
        for (kind, prior) in [
            ("resolution", resolved(artifact)),
            ("abstention", abstained(artifact)),
            ("reopening", reopened(artifact)),
        ] {
            assert_eq!(
                decide(&recorded_under(prior)?, &claims),
                Err(PolicyError::TransitionIdentityConflict),
                "{kind} {artifact} recorded under policy 3"
            );
        }
    }
    Ok(())
}

// The conflict, the policy and the authority decision each name an artifact
// of their own. The conflict may not be a claim (InvalidClaims) or an evidence
// entry (InvalidEvidence); the policy and the authority decision may not be
// the conflict, a claim, an evidence entry, or each other. A conflict that is
// one claim and is cited by the other is refused as a claim in either order.
#[test]
fn conflict_policy_and_authority_identities_name_no_other_role() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, ClaimFacts, ConflictDecision, ConflictRequest, ConflictState,
        MemoryPolicy, PolicyError, ResolverCapability,
    };

    let policy = crate::support::policy()?;
    // The left claim has three current supports and a retracted one; the right
    // claim shares one support and a current counterexample vetoes it.
    let mut claims = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let mut withdrawn = crate::support::evidence(33);
    withdrawn.retracted = true;
    claims[0].support.push(withdrawn);
    claims[1].counterexamples.push(crate::support::evidence(71));
    let decide = |conflict: u8, policy: &MemoryPolicy, authority: u8, claims: &Vec<ClaimFacts>| {
        let ConflictState::Open(mut open) = crate::support::open_state(claims) else {
            return Err(PolicyError::ConflictIdentityMismatch);
        };
        open.conflict_identity = crate::support::content(conflict);
        let mut actor = crate::support::actor(vec![ResolverCapability::Resolve]);
        actor.decision_identity = crate::support::content(authority);
        decide_conflict(ConflictRequest {
            policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(conflict),
            prior_state: &ConflictState::Open(open),
            claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(90),
            event_identity: crate::support::content(91),
        })
    };

    // Conflict 2, policy 1 and authority decision 80 resolve for the left claim.
    let ConflictDecision::Resolve(plan) = decide(2, &policy, 80, &claims)? else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.selected_claim,
        Some(crate::support::content(10))
    );

    for conflict in [10, 11] {
        assert_eq!(
            decide(conflict, &policy, 80, &claims),
            Err(PolicyError::InvalidClaims),
            "conflict {conflict}"
        );
    }
    for conflict in [30, 31, 33, 71] {
        assert_eq!(
            decide(conflict, &policy, 80, &claims),
            Err(PolicyError::InvalidEvidence),
            "conflict {conflict}"
        );
    }
    for taken in [2, 10, 11, 30, 31, 33, 71] {
        let reused = crate::support::policy_with_identity(crate::support::content(taken))?;
        assert_eq!(
            decide(2, &reused, 80, &claims),
            Err(PolicyError::RoleIdentityConflict),
            "policy {taken}"
        );
        assert_eq!(
            decide(2, &policy, taken, &claims),
            Err(PolicyError::RoleIdentityConflict),
            "authority decision {taken}"
        );
    }
    let reused = crate::support::policy_with_identity(crate::support::content(80))?;
    assert_eq!(
        decide(2, &reused, 80, &claims),
        Err(PolicyError::RoleIdentityConflict)
    );

    // The conflict is the right claim and the left claim cites it as support.
    let mut cited = claims.clone();
    cited[0].support.push(crate::support::evidence(11));
    let mut reversed = cited.clone();
    reversed.reverse();
    for order in [&cited, &reversed] {
        assert_eq!(
            decide(11, &policy, 80, order),
            Err(PolicyError::InvalidClaims)
        );
    }
    Ok(())
}

// Support must be currently admitted and unretracted, and a claim must be inside
// its age and validity window; otherwise the conflict abstains for insufficiency.
#[test]
fn stale_or_unadmitted_support_cannot_win() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, AbstentionReason, ClaimFacts, ConflictDecision, ConflictRequest,
        ConflictState, MemoryPolicy, ResolverCapability,
    };

    let policy: MemoryPolicy = crate::support::policy()?;
    let base: Vec<ClaimFacts> = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 2,
    })?;
    let actor = crate::support::actor(vec![ResolverCapability::Resolve]);
    let reason = |claims: &Vec<ClaimFacts>,
                  state: &ConflictState|
     -> Result<
        AbstentionReason,
        neural_stream_memory_ir_policy_core::resolution::PolicyError,
    > {
        let decision = decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: state,
            claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(90),
            event_identity: crate::support::content(91),
        })?;
        let ConflictDecision::Abstain(plan) = decision else {
            return Err(
                neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidClaims,
            );
        };
        let ConflictState::Abstained(abstention) = plan.next_state else {
            return Err(
                neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidClaims,
            );
        };
        Ok(abstention.reason)
    };

    let mut unadmitted = base.clone();
    for claim in &mut unadmitted {
        for fact in &mut claim.support {
            fact.admitted = false;
        }
    }
    assert_eq!(
        reason(&unadmitted, &crate::support::open_state(&unadmitted)),
        Ok(AbstentionReason::InsufficientSupport)
    );

    let mut retracted = base.clone();
    for claim in &mut retracted {
        for fact in &mut claim.support {
            fact.retracted = true;
        }
    }
    assert_eq!(
        reason(&retracted, &crate::support::open_state(&retracted)),
        Ok(AbstentionReason::InsufficientSupport)
    );

    let mut future_claims = base.clone();
    for claim in &mut future_claims {
        claim.recorded_at = 300;
    }
    assert_eq!(
        reason(&future_claims, &crate::support::open_state(&future_claims)),
        Ok(AbstentionReason::InsufficientSupport)
    );

    // The age window is inclusive at both ends: a claim recorded at the decision
    // instant or exactly the maximum age earlier still counts, and the equal claims
    // then abstain for equal support. One second older and neither counts.
    for (recorded_at, expected) in [
        (200, AbstentionReason::EqualSupport),
        (200 - 1_000, AbstentionReason::EqualSupport),
        (200 - 1_001, AbstentionReason::InsufficientSupport),
        // An age that overflows is not a current age.
        (i64::MIN, AbstentionReason::InsufficientSupport),
    ] {
        let mut aged_claims = base.clone();
        for claim in &mut aged_claims {
            claim.recorded_at = recorded_at;
        }
        assert_eq!(
            reason(&aged_claims, &crate::support::open_state(&aged_claims)),
            Ok(expected),
            "claims recorded at {recorded_at}"
        );
    }

    // A claim from a source authority or scope the policy does not admit is never
    // evaluated: with no admitted claim the conflict abstains for that reason, and
    // a better-supported foreign claim cannot outvote an admitted one.
    let text = |field: &'static str, value: &str| {
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(field, value)
            .map_err(|_error| "fixture text must validate")
    };
    let mut foreign = base.clone();
    for claim in &mut foreign {
        claim.source_scope = text("scope", "other-evidence")?;
    }
    assert_eq!(
        reason(&foreign, &crate::support::open_state(&foreign)),
        Ok(AbstentionReason::NoAdmittedSource)
    );
    let mut mixed = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 3,
    })?;
    mixed[1].source_authority = text("authority", "other-observer")?;
    let decision = decide_conflict(ConflictRequest {
        policy: &policy,
        policy_identity: Some(policy.identity()),
        conflict_identity: crate::support::content(2),
        prior_state: &crate::support::open_state(&mixed),
        claims: &mixed,
        actor: &actor,
        current_time: Some(200),
        transition_artifact_identity: crate::support::content(90),
        event_identity: crate::support::content(91),
    })?;
    let ConflictDecision::Resolve(plan) = decision else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.selected_claim,
        Some(crate::support::content(10))
    );

    let mut boundary_expired_support = base.clone();
    for claim in &mut boundary_expired_support {
        for fact in &mut claim.support {
            fact.valid_until = Some(200);
        }
    }
    assert_eq!(
        reason(
            &boundary_expired_support,
            &crate::support::open_state(&boundary_expired_support)
        ),
        Ok(AbstentionReason::InsufficientSupport)
    );

    let mut expired_claims = base;
    for claim in &mut expired_claims {
        claim.valid_until = Some(200);
    }
    assert_eq!(
        reason(
            &expired_claims,
            &crate::support::open_state(&expired_claims)
        ),
        Ok(AbstentionReason::InsufficientSupport)
    );
    Ok(())
}

// Resolver authority counts only from its observation instant up to, not at, its
// expiry.
#[test]
fn resolver_authority_is_current_from_observation_until_expiry() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, ConflictDecision, ConflictRequest, KeepOpenDecision, KeepOpenReason,
        MemoryPolicy, ResolverCapability,
    };

    let claims = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 2,
    })?;
    let state = crate::support::open_state(&claims);
    let policy = crate::support::policy()?;
    let decide =
        |policy: &MemoryPolicy,
         actor: &neural_stream_memory_ir_policy_core::resolution::ActorFacts| {
            decide_conflict(ConflictRequest {
                policy,
                policy_identity: Some(policy.identity()),
                conflict_identity: crate::support::content(2),
                prior_state: &state,
                claims: &claims,
                actor,
                current_time: Some(200),
                transition_artifact_identity: crate::support::content(90),
                event_identity: crate::support::content(91),
            })
        };
    let denied = ConflictDecision::KeepOpen(KeepOpenDecision {
        reason: KeepOpenReason::ResolverAuthorityRequired,
        use_excluded: true,
    });

    let mut observed_now = crate::support::actor(vec![ResolverCapability::Resolve]);
    observed_now.observed_at = 200;
    assert!(matches!(
        decide(&policy, &observed_now)?,
        ConflictDecision::Resolve(_)
    ));

    let mut observed_late = observed_now.clone();
    observed_late.observed_at = 201;
    assert_eq!(decide(&policy, &observed_late)?, denied);

    let mut expired_now = observed_now;
    expired_now.valid_until = 200;
    assert_eq!(decide(&policy, &expired_now)?, denied);

    Ok(())
}

// A resolution reopens when its own validity bound passed, when a recorded evidence
// identity is absent, unadmitted or expired, or when the selected claim is absent.
#[test]
fn resolution_reopens_on_local_invalidation() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, ClaimFacts, ConflictDecision, ConflictRequest, ConflictState,
        KeepOpenDecision, KeepOpenReason, MemoryPolicy, ReopenReason, ReopenedState,
        ResolutionState, ResolverCapability,
    };

    let policy: MemoryPolicy = crate::support::policy()?;
    let base: Vec<ClaimFacts> = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let claimed = crate::support::open_state(&base);
    let resolve_actor = crate::support::actor(vec![ResolverCapability::Resolve]);
    let ConflictDecision::Resolve(plan) = decide_conflict(ConflictRequest {
        policy: &policy,
        policy_identity: Some(policy.identity()),
        conflict_identity: crate::support::content(2),
        prior_state: &claimed,
        claims: &base,
        actor: &resolve_actor,
        current_time: Some(200),
        transition_artifact_identity: crate::support::content(90),
        event_identity: crate::support::content(91),
    })?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Resolved(resolution) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    let reopen_actor = crate::support::actor(vec![ResolverCapability::Reopen]);
    let reopen = |claims: &Vec<ClaimFacts>,
                  resolution: &ResolutionState,
                  time: i64|
     -> Result<
        Result<Vec<ReopenReason>, KeepOpenReason>,
        neural_stream_memory_ir_policy_core::resolution::PolicyError,
    > {
        match decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: &ConflictState::Resolved(resolution.clone()),
            claims,
            actor: &reopen_actor,
            current_time: Some(time),
            transition_artifact_identity: crate::support::content(92),
            event_identity: crate::support::content(93),
        })? {
            ConflictDecision::Reopen(plan) => match plan.next_state {
                ConflictState::Reopened(ReopenedState { reasons, .. }) => Ok(Ok(reasons)),
                _other => {
                    Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidClaims)
                }
            },
            ConflictDecision::KeepOpen(KeepOpenDecision { reason, .. }) => Ok(Err(reason)),
            _other => {
                Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidClaims)
            }
        }
    };

    // The resolved state is still current at the decision instant it was built for.
    assert_eq!(
        reopen(&base, &resolution, 200),
        Ok(Err(KeepOpenReason::ResolutionStillCurrent))
    );
    // A still-current resolution stays usable: keeping it open excludes no use.
    assert_eq!(
        decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: &ConflictState::Resolved(resolution.clone()),
            claims: &base,
            actor: &reopen_actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(92),
            event_identity: crate::support::content(93),
        }),
        Ok(ConflictDecision::KeepOpen(KeepOpenDecision {
            reason: KeepOpenReason::ResolutionStillCurrent,
            use_excluded: false,
        }))
    );

    let mut expired_bound = resolution.clone();
    expired_bound.valid_until = 150;
    assert_eq!(
        reopen(&base, &expired_bound, 200),
        Ok(Ok(vec![ReopenReason::TemporalExpiry]))
    );

    // Expiry is exclusive: the resolution is already expired at its bound.
    let mut expiring_bound = resolution.clone();
    expiring_bound.valid_until = 200;
    assert_eq!(
        reopen(&base, &expiring_bound, 200),
        Ok(Ok(vec![ReopenReason::TemporalExpiry]))
    );

    // The selected claim outgrowing the policy's maximum age reopens it too.
    let mut aged = base.clone();
    aged[0].recorded_at = 200 - 1_001;
    assert_eq!(
        reopen(&aged, &resolution, 200),
        Ok(Ok(vec![ReopenReason::TemporalExpiry]))
    );

    let mut unadmitted = base.clone();
    unadmitted[0].support[0].admitted = false;
    assert_eq!(
        reopen(&unadmitted, &resolution, 200),
        Ok(Ok(vec![ReopenReason::SupportInvalidated]))
    );

    let mut expired_evidence = base.clone();
    expired_evidence[0].support[0].valid_until = Some(200);
    assert_eq!(
        reopen(&expired_evidence, &resolution, 200),
        Ok(Ok(vec![ReopenReason::TemporalExpiry]))
    );

    let mut absent_evidence = resolution.clone();
    absent_evidence.evidence.push(crate::support::content(199));
    assert_eq!(
        reopen(&base, &absent_evidence, 200),
        Ok(Ok(vec![ReopenReason::SupportInvalidated]))
    );

    let mut absent_claim = resolution.clone();
    absent_claim.selected_claim = crate::support::content(198);
    assert_eq!(
        reopen(&base, &absent_claim, 200),
        Ok(Ok(vec![ReopenReason::SupportInvalidated]))
    );
    Ok(())
}

// A resolution rests on the distinct support it recorded. One that records
// none, or, under the policy that made it, fewer distinct supports than that
// policy's minimum, reopens for invalidated support before further use, even
// when every entry it does record still holds. Under another policy it reopens
// for the drift, and only an empty record also invalidates its support, since
// the earlier policy's minimum may have been lower.
// r[verify memory_policy.reopening]
#[test]
fn a_resolution_without_its_minimum_recorded_support_reopens() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, ClaimFacts, ConflictDecision, ConflictRequest, ConflictState,
        KeepOpenDecision, KeepOpenReason, MemoryPolicy, ReopenReason, ResolutionState,
        ResolverCapability, TransitionPlan,
    };

    let policy: MemoryPolicy = crate::support::policy()?;
    let drifted: MemoryPolicy = crate::support::policy_with_identity(crate::support::content(3))?;
    // The left claim wins three supports to one; the policy needs two.
    let base: Vec<ClaimFacts> = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let resolve_actor = crate::support::actor(vec![ResolverCapability::Resolve]);
    let ConflictDecision::Resolve(plan) = decide_conflict(ConflictRequest {
        policy: &policy,
        policy_identity: Some(policy.identity()),
        conflict_identity: crate::support::content(2),
        prior_state: &crate::support::open_state(&base),
        claims: &base,
        actor: &resolve_actor,
        current_time: Some(200),
        transition_artifact_identity: crate::support::content(90),
        event_identity: crate::support::content(91),
    })?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Resolved(resolution) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        resolution.evidence,
        [
            crate::support::content(30),
            crate::support::content(31),
            crate::support::content(32)
        ]
    );
    let reopen_actor = crate::support::actor(vec![ResolverCapability::Reopen]);
    // The reopening reasons, or why the resolution stays as it is.
    let decide = |policy: &MemoryPolicy,
                  claims: &Vec<ClaimFacts>,
                  recorded: &[u8]|
     -> Result<Result<Vec<ReopenReason>, KeepOpenDecision>, TestError> {
        let prior = ConflictState::Resolved(ResolutionState {
            evidence: recorded
                .iter()
                .map(|byte| crate::support::content(*byte))
                .collect(),
            ..resolution.clone()
        });
        match decide_conflict(ConflictRequest {
            policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: crate::support::content(2),
            prior_state: &prior,
            claims,
            actor: &reopen_actor,
            current_time: Some(200),
            transition_artifact_identity: crate::support::content(92),
            event_identity: crate::support::content(93),
        })? {
            ConflictDecision::Reopen(TransitionPlan {
                next_state: ConflictState::Reopened(state),
                ..
            }) => Ok(Ok(state.reasons)),
            ConflictDecision::KeepOpen(keep) => Ok(Err(keep)),
            _other => Err(TestError::UnexpectedDecision),
        }
    };
    let current = Err(KeepOpenDecision {
        reason: KeepOpenReason::ResolutionStillCurrent,
        use_excluded: false,
    });
    let mut retracted = base.clone();
    retracted[0].support[0].retracted = true;
    let mut expired = base.clone();
    expired[0].support[0].valid_until = Some(200);

    // The recorded list the policy produced, and one with exactly the minimum,
    // keep the resolution current until a recorded entry fails.
    assert_eq!(decide(&policy, &base, &[30, 31, 32])?, current);
    assert_eq!(decide(&policy, &base, &[30, 31])?, current);
    assert_eq!(
        decide(&policy, &retracted, &[30, 31, 32])?,
        Ok(vec![ReopenReason::EvidenceRetracted])
    );
    assert_eq!(
        decide(&policy, &expired, &[30, 31, 32])?,
        Ok(vec![ReopenReason::TemporalExpiry])
    );

    // No record, one below the minimum, or one entry twice, whether or not an
    // input the record leaves out has failed.
    for claims in [&base, &retracted, &expired] {
        for recorded in [&[][..], &[32], &[31, 31]] {
            assert_eq!(
                decide(&policy, claims, recorded)?,
                Ok(vec![ReopenReason::SupportInvalidated]),
                "recorded {recorded:?}"
            );
        }
    }

    // Under another policy the drift reopens the resolution; only an empty
    // record also invalidates its support.
    assert_eq!(
        decide(&drifted, &base, &[30, 31, 32])?,
        Ok(vec![ReopenReason::PolicyDrift])
    );
    assert_eq!(
        decide(&drifted, &base, &[32])?,
        Ok(vec![ReopenReason::PolicyDrift])
    );
    assert_eq!(
        decide(&drifted, &base, &[])?,
        Ok(vec![
            ReopenReason::SupportInvalidated,
            ReopenReason::PolicyDrift
        ])
    );
    Ok(())
}

// The request must name its prior conflict, carry exactly the retained claims,
// bound each evidence list, and use fresh transition identities.
#[test]
fn request_bindings_claim_sets_evidence_and_transition_ids_are_exact() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, ClaimFacts, ConflictDecision, ConflictRequest, PolicyError,
    };

    let policy = crate::support::policy()?;
    let base: Vec<ClaimFacts> = crate::support::claims(crate::support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 2,
    })?;
    let state = crate::support::open_state(&base);
    let actor = crate::support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    fn request<'a>(
        policy: &'a neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
        claims: &'a Vec<ClaimFacts>,
        state: &'a neural_stream_memory_ir_policy_core::resolution::ConflictState,
        actor: &'a neural_stream_memory_ir_policy_core::resolution::ActorFacts,
        conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        transition: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> ConflictRequest<'a> {
        ConflictRequest {
            policy,
            policy_identity: Some(policy.identity()),
            conflict_identity,
            prior_state: state,
            claims,
            actor,
            current_time: Some(200),
            transition_artifact_identity: transition,
            event_identity: crate::support::content(91),
        }
    }
    let ok = decide_conflict(request(
        &policy,
        &base,
        &state,
        &actor,
        crate::support::content(2),
        crate::support::content(90),
    ));
    assert_ne!(ok, Err(PolicyError::ConflictIdentityMismatch));

    assert_eq!(
        decide_conflict(request(
            &policy,
            &base,
            &state,
            &actor,
            crate::support::content(5),
            crate::support::content(90)
        )),
        Err(PolicyError::ConflictIdentityMismatch)
    );

    let mut other_claims = base.clone();
    other_claims[1].identity = crate::support::content(99);
    assert_eq!(
        decide_conflict(request(
            &policy,
            &other_claims,
            &state,
            &actor,
            crate::support::content(2),
            crate::support::content(90)
        )),
        Err(PolicyError::StateClaimMismatch)
    );

    let mut crowded_evidence = base.clone();
    crowded_evidence[0].support = (1..=65_u8).map(crate::support::evidence).collect();
    assert_eq!(
        decide_conflict(request(
            &policy,
            &crowded_evidence,
            &state,
            &actor,
            crate::support::content(2),
            crate::support::content(90)
        )),
        Err(PolicyError::InvalidEvidence)
    );

    let mut crowded_counterexamples = base.clone();
    crowded_counterexamples[0].counterexamples =
        (120..=184_u8).map(crate::support::evidence).collect();
    assert_eq!(
        decide_conflict(request(
            &policy,
            &crowded_counterexamples,
            &state,
            &actor,
            crate::support::content(2),
            crate::support::content(90)
        )),
        Err(PolicyError::InvalidEvidence)
    );

    // One evidence identity may appear once per claim, across support and
    // counterexamples alike.
    for repeat in [
        |claim: &mut ClaimFacts| {
            let first = claim.support[0];
            claim.support.push(first);
        },
        |claim: &mut ClaimFacts| {
            let first = claim.support[0];
            claim.counterexamples.push(first);
        },
    ] {
        let mut repeated = base.clone();
        repeat(&mut repeated[0]);
        assert_eq!(
            decide_conflict(request(
                &policy,
                &repeated,
                &crate::support::open_state(&repeated),
                &actor,
                crate::support::content(2),
                crate::support::content(90)
            )),
            Err(PolicyError::InvalidEvidence)
        );
    }

    // Sixty-four support facts and sixty-four counterexamples are both admitted: the
    // fully supported claim wins over the vetoed one.
    let mut widest_evidence = base.clone();
    widest_evidence[0].support = (120..184_u8).map(crate::support::evidence).collect();
    widest_evidence[1].counterexamples = (184..248_u8).map(crate::support::evidence).collect();
    let widest_state = crate::support::open_state(&widest_evidence);
    let decision = decide_conflict(request(
        &policy,
        &widest_evidence,
        &widest_state,
        &actor,
        crate::support::content(2),
        crate::support::content(90),
    ));
    let Ok(ConflictDecision::Resolve(plan)) = decision else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.selected_claim,
        Some(crate::support::content(10))
    );

    assert_eq!(
        decide_conflict(request(
            &policy,
            &base,
            &state,
            &actor,
            crate::support::content(2),
            crate::support::content(2)
        )),
        Err(PolicyError::TransitionIdentityConflict)
    );
    Ok(())
}

// Evidence is an artifact other than the claim it bears on, the conflict that
// groups the claims, and the conflict's own transitions: the prior state's
// artifact and the resolution a reopened prior state excluded. A claim that
// lists one of them, as support or as a counterexample, is refused whatever
// facts the entry reports; otherwise the claim would count toward its own
// minimum support, or veto itself. Distinct evidence still counts and still
// vetoes.
// r[verify memory_policy.authority]
#[test]
fn evidence_may_not_name_its_own_claim_or_the_conflict() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, AbstentionReason, AbstentionState, ClaimFacts, ConflictDecision,
        ConflictRequest, ConflictState, EvidenceFact, PolicyError, ReopenReason, ReopenedState,
        ResolverCapability, TransitionPlan,
    };

    let policy = support::policy()?;
    let actor = support::actor(vec![ResolverCapability::Resolve]);
    let decide = |claims: &Vec<ClaimFacts>| {
        decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: support::content(2),
            prior_state: &support::open_state(claims),
            claims,
            actor: &actor,
            current_time: Some(200),
            transition_artifact_identity: support::content(90),
            event_identity: support::content(91),
        })
    };

    // One support each is below the policy minimum of two, so the conflict
    // abstains; a second, distinct support resolves it for that claim.
    let base = support::claims(support::ClaimPair {
        left_artifacts: 1,
        right_artifacts: 1,
    })?;
    let ConflictDecision::Abstain(plan) = decide(&base)? else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Abstained(abstention) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(abstention.reason, AbstentionReason::InsufficientSupport);
    let mut supported = base.clone();
    supported[0].support.push(support::evidence(40));
    let ConflictDecision::Resolve(plan) = decide(&supported)? else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));

    // Either claim, either role, its own identity or the conflict's, current
    // or retracted.
    let roles: [fn(&mut ClaimFacts, EvidenceFact); 2] = [
        |claim, fact| claim.support.push(fact),
        |claim, fact| claim.counterexamples.push(fact),
    ];
    for (index, own) in [(0, 10_u8), (1, 11)] {
        for named in [own, 2] {
            for (role, cite) in roles.iter().enumerate() {
                for retracted in [false, true] {
                    let mut cited = base.clone();
                    let mut fact = support::evidence(named);
                    fact.retracted = retracted;
                    cite(&mut cited[index], fact);
                    assert_eq!(
                        decide(&cited),
                        Err(PolicyError::InvalidEvidence),
                        "claim {own} names {named} in role {role}, retracted {retracted}"
                    );
                }
            }
        }
    }

    // A counterexample naming another artifact still vetoes the claim it
    // counters, and the competitor is selected instead.
    let mut countered = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 2,
    })?;
    let ConflictDecision::Resolve(plan) = decide(&countered)? else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    countered[0].counterexamples.push(support::evidence(99));
    let ConflictDecision::Resolve(plan) = decide(&countered)? else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(11)));

    // After a resolution (artifact 90), an abstention (95), or a reopening
    // (92) that excluded resolution 90.
    let both = support::actor(vec![
        ResolverCapability::Resolve,
        ResolverCapability::Reopen,
    ]);
    let after = |prior: &ConflictState, claims: &Vec<ClaimFacts>| {
        decide_conflict(ConflictRequest {
            policy: &policy,
            policy_identity: Some(policy.identity()),
            conflict_identity: support::content(2),
            prior_state: prior,
            claims,
            actor: &both,
            current_time: Some(200),
            transition_artifact_identity: support::content(96),
            event_identity: support::content(97),
        })
    };
    let selected = |decision| match decision {
        ConflictDecision::Resolve(plan) => Ok(plan.effect.selected_claim),
        _other => Err(TestError::UnexpectedDecision),
    };
    let abstained_for = |decision| match decision {
        ConflictDecision::Abstain(TransitionPlan {
            next_state: ConflictState::Abstained(state),
            ..
        }) => Ok(state.reason),
        _other => Err(TestError::UnexpectedDecision),
    };
    let leading = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let ConflictDecision::Resolve(plan) = decide(&leading)? else {
        return Err(TestError::UnexpectedDecision);
    };
    let resolved = plan.next_state;
    let identities = vec![support::content(10), support::content(11)];
    let abstained = ConflictState::Abstained(AbstentionState {
        artifact_identity: support::content(95),
        conflict_identity: support::content(2),
        claims: identities.clone(),
        evidence: Vec::new(),
        policy_identity: policy.identity(),
        reason: AbstentionReason::InsufficientSupport,
    });
    let reopened = ConflictState::Reopened(ReopenedState {
        artifact_identity: support::content(92),
        conflict_identity: support::content(2),
        prior_resolution: support::content(90),
        claims: identities,
        evidence: Vec::new(),
        policy_identity: policy.identity(),
        reasons: vec![ReopenReason::EvidenceRetracted],
    });

    // The competitor ties the resolved claim, so its selection changed; the
    // resolution cited as a fourth support would keep it current.
    let mut tied = leading.clone();
    tied[1].support.push(support::evidence(33));
    tied[1].support.push(support::evidence(34));
    let ConflictDecision::Reopen(TransitionPlan {
        next_state: ConflictState::Reopened(state),
        ..
    }) = after(&resolved, &tied)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(state.reasons, [ReopenReason::SelectionChanged]);
    tied[0].support.push(support::evidence(90));
    assert_eq!(after(&resolved, &tied), Err(PolicyError::InvalidEvidence));

    // One support each abstains after an abstention or a reopening; a second,
    // distinct support resolves, and the abstention, the reopening, or the
    // resolution it excluded cited as that support are refused.
    for prior in [&abstained, &reopened] {
        assert_eq!(
            abstained_for(after(prior, &base)?)?,
            AbstentionReason::InsufficientSupport
        );
        assert_eq!(
            selected(after(prior, &supported)?)?,
            Some(support::content(10))
        );
    }
    for (prior, named) in [(&abstained, 95), (&reopened, 92), (&reopened, 90)] {
        let mut cited = base.clone();
        cited[0].support.push(support::evidence(named));
        assert_eq!(
            after(prior, &cited),
            Err(PolicyError::InvalidEvidence),
            "support {named}"
        );
    }

    // Either claim, either role, current or retracted, after each prior state.
    for (prior, named) in [
        (&resolved, 90),
        (&abstained, 95),
        (&reopened, 92),
        (&reopened, 90),
    ] {
        for index in [0, 1] {
            for (role, cite) in roles.iter().enumerate() {
                for retracted in [false, true] {
                    let mut cited = base.clone();
                    let mut fact = support::evidence(named);
                    fact.retracted = retracted;
                    cite(&mut cited[index], fact);
                    assert_eq!(
                        after(prior, &cited),
                        Err(PolicyError::InvalidEvidence),
                        "claim {index} names {named} in role {role}, retracted {retracted}"
                    );
                }
            }
        }
    }
    Ok(())
}

// The all-zero digest names no content, so no identity a decision binds may be
// it: the policy, conflict, claims, evidence, new transition and event, the
// authority decision, or the prior state's transition artifact. An absent
// support identity would otherwise count toward the minimum support.
// r[verify memory_policy.contract]
// r[verify memory_policy.authority]
#[test]
fn an_absent_identity_refuses_the_decision() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        decide_conflict, AbstentionReason, AbstentionState, ActorFacts, ClaimFacts,
        ConflictDecision, ConflictRequest, ConflictState, MemoryPolicy, PolicyError, ReopenReason,
        ReopenedState, ResolverCapability,
    };

    #[derive(Clone)]
    struct Inputs {
        policy: MemoryPolicy,
        policy_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
        claims: Vec<ClaimFacts>,
        state: ConflictState,
        actor: ActorFacts,
        transition: neural_stream_memory_ir_contracts_core::ContentIdentity,
        event: neural_stream_memory_ir_contracts_core::ContentIdentity,
    }
    fn decide(inputs: &Inputs) -> Result<ConflictDecision, PolicyError> {
        decide_conflict(ConflictRequest {
            policy: &inputs.policy,
            policy_identity: inputs.policy_identity,
            conflict_identity: inputs.state.conflict_identity(),
            prior_state: &inputs.state,
            claims: &inputs.claims,
            actor: &inputs.actor,
            current_time: Some(200),
            transition_artifact_identity: inputs.transition,
            event_identity: inputs.event,
        })
    }
    let zero = support::content(0);
    let policy = support::policy()?;
    // Two supports meet the policy minimum, so the left claim wins only while
    // both of its supports count.
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 1,
    })?;
    let open = Inputs {
        policy_identity: Some(policy.identity()),
        policy: policy.clone(),
        state: support::open_state(&claims),
        claims,
        actor: support::actor(vec![
            ResolverCapability::Resolve,
            ResolverCapability::Reopen,
        ]),
        transition: support::content(90),
        event: support::content(91),
    };
    let changed = |base: &Inputs, change: &dyn Fn(&mut Inputs)| {
        let mut inputs = base.clone();
        change(&mut inputs);
        decide(&inputs)
    };
    let restate = |inputs: &mut Inputs| inputs.state = support::open_state(&inputs.claims);

    let Ok(ConflictDecision::Resolve(plan)) = decide(&open) else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));

    // A policy bound to the absent identity decides nothing, and a request may
    // not name the absent identity for a bound policy.
    let unbound_policy = support::policy_with_identity(zero)?;
    assert_eq!(
        changed(&open, &|inputs: &mut Inputs| {
            inputs.policy = unbound_policy.clone();
            inputs.policy_identity = Some(zero);
        }),
        Err(PolicyError::MissingPolicyIdentity)
    );
    assert_eq!(
        changed(&open, &|inputs: &mut Inputs| inputs.policy_identity =
            Some(zero)),
        Err(PolicyError::MissingPolicyIdentity)
    );

    let absent: [&dyn Fn(&mut Inputs); 7] = [
        &|inputs| {
            if let ConflictState::Open(state) = &mut inputs.state {
                state.conflict_identity = zero;
            }
        },
        &|inputs| {
            inputs.claims[0].identity = zero;
            restate(inputs);
        },
        &|inputs| {
            inputs.claims[0].support[0].identity = zero;
            restate(inputs);
        },
        &|inputs| {
            inputs.claims[1].counterexamples.push(support::evidence(0));
            restate(inputs);
        },
        &|inputs| inputs.transition = zero,
        &|inputs| inputs.event = zero,
        &|inputs| inputs.actor.decision_identity = zero,
    ];
    for change in absent {
        assert_eq!(changed(&open, change), Err(PolicyError::MissingIdentity));
    }

    // A reopening names the prior resolution as its lineage.
    let mut reopening = open.clone();
    reopening.state = plan.next_state;
    reopening.claims[0].support[0].retracted = true;
    reopening.transition = support::content(92);
    reopening.event = support::content(93);
    assert!(matches!(
        decide(&reopening),
        Ok(ConflictDecision::Reopen(_))
    ));
    assert_eq!(
        changed(&reopening, &|inputs: &mut Inputs| {
            if let ConflictState::Resolved(state) = &mut inputs.state {
                state.artifact_identity = zero;
            }
        }),
        Err(PolicyError::MissingIdentity)
    );

    // A prior abstention or reopening names its artifact as well.
    let claim_identities = vec![support::content(10), support::content(11)];
    let abstained = |artifact_identity| {
        ConflictState::Abstained(AbstentionState {
            artifact_identity,
            conflict_identity: support::content(2),
            claims: claim_identities.clone(),
            evidence: Vec::new(),
            policy_identity: policy.identity(),
            reason: AbstentionReason::InsufficientSupport,
        })
    };
    let reopened = |artifact_identity| {
        ConflictState::Reopened(ReopenedState {
            artifact_identity,
            conflict_identity: support::content(2),
            prior_resolution: support::content(90),
            claims: claim_identities.clone(),
            evidence: Vec::new(),
            policy_identity: policy.identity(),
            reasons: vec![ReopenReason::EvidenceRetracted],
        })
    };
    let priors: [&dyn Fn(neural_stream_memory_ir_contracts_core::ContentIdentity) -> ConflictState;
        2] = [&abstained, &reopened];
    for prior in priors {
        let mut redecided = open.clone();
        redecided.transition = support::content(92);
        redecided.event = support::content(93);
        redecided.state = prior(support::content(95));
        assert!(matches!(
            decide(&redecided),
            Ok(ConflictDecision::Resolve(_))
        ));
        redecided.state = prior(zero);
        assert_eq!(decide(&redecided), Err(PolicyError::MissingIdentity));
    }
    Ok(())
}

// Admitted source scopes and resolver capabilities have canonical order.
#[test]
fn policy_scopes_and_capabilities_are_sorted() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        MemoryPolicy, ResolverCapability, SourceScope,
    };

    let scope = |authority: &str| -> Result<SourceScope, &'static str> {
        Ok(SourceScope {
            authority: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "authority",
                authority,
            )
            .map_err(|_| "authority must validate")?,
            scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "scope",
                "memory-evidence",
            )
            .map_err(|_| "scope must validate")?,
        })
    };
    let mut draft = support::draft()?;
    draft.source_scopes = vec![scope("z-authority")?, scope("a-authority")?];
    draft.resolver_capabilities = vec![ResolverCapability::Reopen, ResolverCapability::Resolve];

    let policy = MemoryPolicy::admit(draft)?;
    assert_eq!(
        policy
            .source_scopes()
            .iter()
            .map(|source| source.authority.as_str())
            .collect::<Vec<_>>(),
        ["a-authority", "z-authority"]
    );
    assert_eq!(
        policy.resolver_capabilities(),
        [ResolverCapability::Resolve, ResolverCapability::Reopen]
    );
    Ok(())
}

// Prior-state claim order does not change set equality or the decision.
#[test]
fn prior_state_claims_are_compared_as_a_sorted_set() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ResolverCapability};

    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let mut prior_claims = claims.clone();
    prior_claims.reverse();
    let state = support::open_state(&prior_claims);
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &claims, &state, &actor, 200, 92)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    Ok(())
}

// Request claim order does not change set equality or the decision.
#[test]
fn observed_claims_are_compared_as_a_sorted_set() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ResolverCapability};

    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let state = support::open_state(&claims);
    let mut observed = claims.clone();
    observed.reverse();
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &observed, &state, &actor, 200, 94)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    Ok(())
}

// Selection chooses the candidate with greater valid support, not first input.
#[test]
fn greater_support_wins_when_it_appears_later() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ResolverCapability};

    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 2,
        right_artifacts: 3,
    })?;
    let state = support::open_state(&claims);
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &claims, &state, &actor, 200, 96)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(11)));
    Ok(())
}

// Selected evidence is returned in content-identity order.
#[test]
fn selected_support_evidence_is_sorted() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        ConflictDecision, ConflictState, ResolverCapability,
    };

    let policy = support::policy()?;
    let mut claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    claims[0].support.reverse();
    let state = support::open_state(&claims);
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &claims, &state, &actor, 200, 98)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Resolved(resolution) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        resolution.evidence,
        [
            support::content(30),
            support::content(31),
            support::content(32)
        ]
    );
    Ok(())
}

// Effect plans retain claim identities in content-identity order.
#[test]
fn retained_claim_identities_are_sorted() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ResolverCapability};

    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let state = support::open_state(&claims);
    let mut observed = claims.clone();
    observed.reverse();
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &observed, &state, &actor, 200, 100)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.retained_claims,
        [support::content(10), support::content(11)]
    );
    Ok(())
}

// Effect plans retain distinct evidence identities in canonical order.
#[test]
fn retained_evidence_is_sorted_and_deduplicated_across_claims() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ResolverCapability};

    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let state = support::open_state(&claims);
    let actor = support::actor(vec![ResolverCapability::Resolve]);

    let ConflictDecision::Resolve(plan) = decide!(&policy, &claims, &state, &actor, 200, 102)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        plan.effect.retained_evidence,
        [
            support::content(30),
            support::content(31),
            support::content(32)
        ]
    );
    Ok(())
}
