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

fn resolved_state(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> Result<neural_stream_memory_ir_policy_core::resolution::ConflictState, TestError> {
    let open = support::open_state(claims);
    let actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let decision = decide!(policy, claims, &open, &actor, 200, 90)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) = decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    Ok(plan.next_state)
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn retraction_policy_drift_and_expiry_reopen_before_use() -> TestResult {
    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let resolved = resolved_state(&policy, &claims)?;
    let reopen_actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
    ]);

    let mut retracted = claims.clone();
    retracted[0].support[0].retracted = true;
    let retracted_decision = decide!(&policy, &retracted, &resolved, &reopen_actor, 200, 92)?;
    let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(plan) =
        retracted_decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert!(matches!(
        plan.next_state,
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Reopened(
            neural_stream_memory_ir_policy_core::resolution::ReopenedState { ref reasons, .. }
        ) if reasons.contains(&neural_stream_memory_ir_policy_core::resolution::ReopenReason::EvidenceRetracted)
    ));
    assert!(!plan.effect.effect_observed);
    assert_eq!(plan.effect.selected_claim, None);

    let no_authority = support::actor(Vec::new());
    let pending = decide!(&policy, &retracted, &resolved, &no_authority, 200, 94)?;
    assert_eq!(
        pending,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::KeepOpen(
            neural_stream_memory_ir_policy_core::resolution::KeepOpenDecision {
                reason: neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ReopeningAuthorityRequired,
                use_excluded: true,
            }
        )
    );

    let changed_policy = support::policy_with_identity(support::content(3))?;
    let drift = decide!(&changed_policy, &claims, &resolved, &reopen_actor, 200, 96)?;
    assert!(matches!(
        drift,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(_)
    ));
    let expired = decide!(&policy, &claims, &resolved, &reopen_actor, 450, 98)?;
    assert!(matches!(
        expired,
        neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(_)
    ));
    Ok(())
}

// r[verify policy_extraction.boundary.conflict_transitions_after_extraction]
#[test]
fn absent_or_changed_policy_identity_fails_before_planning() -> TestResult {
    let policy = support::policy()?;
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let state = support::open_state(&claims);
    let actor = support::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ]);
    let absent = neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
        policy: &policy,
        policy_identity: None,
        conflict_identity: support::content(2),
        prior_state: &state,
        claims: &claims,
        actor: &actor,
        current_time: Some(200),
        transition_artifact_identity: support::content(90),
        event_identity: support::content(91),
    };
    assert_eq!(
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(absent),
        Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::MissingPolicyIdentity)
    );
    let changed = neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
        policy: &policy,
        policy_identity: Some(support::content(9)),
        conflict_identity: support::content(2),
        prior_state: &state,
        claims: &claims,
        actor: &actor,
        current_time: Some(200),
        transition_artifact_identity: support::content(90),
        event_identity: support::content(91),
    };
    assert_eq!(
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(changed),
        Err(neural_stream_memory_ir_policy_core::resolution::PolicyError::PolicyIdentityMismatch)
    );
    Ok(())
}

// Reopening reasons are unique and returned in the enum's canonical order.
// Here the retraction and expiry also change what current policy selects; the
// reasons name only those invalidated inputs, not the changed selection.
#[test]
fn reopening_reasons_are_sorted_and_deduplicated() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        ConflictDecision, ConflictState, ReopenReason, ResolverCapability,
    };

    let policy = support::policy()?;
    let mut claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let resolved = resolved_state(&policy, &claims)?;
    claims[0].support[0].retracted = true;
    let changed_policy = support::policy_with_identity(support::content(3))?;
    let actor = support::actor(vec![ResolverCapability::Reopen]);

    let ConflictDecision::Reopen(plan) =
        decide!(&changed_policy, &claims, &resolved, &actor, 400, 92)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    let ConflictState::Reopened(state) = plan.next_state else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(
        state.reasons,
        [
            ReopenReason::EvidenceRetracted,
            ReopenReason::TemporalExpiry,
            ReopenReason::PolicyDrift,
        ]
    );
    Ok(())
}

/// Decide a resolved conflict again at the instant it was resolved, and return
/// its reopening reasons or why it stays as it is.
fn reconsider(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
    resolved: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
    actor: &neural_stream_memory_ir_policy_core::resolution::ActorFacts,
) -> Result<
    Result<
        Vec<neural_stream_memory_ir_policy_core::resolution::ReopenReason>,
        neural_stream_memory_ir_policy_core::resolution::KeepOpenDecision,
    >,
    TestError,
> {
    use neural_stream_memory_ir_policy_core::resolution::{ConflictDecision, ConflictState};
    match decide!(policy, claims, resolved, actor, 200, 92)? {
        ConflictDecision::Reopen(plan) => match plan.next_state {
            ConflictState::Reopened(state) => Ok(Ok(state.reasons)),
            _other => Err(TestError::UnexpectedDecision),
        },
        ConflictDecision::KeepOpen(keep) => Ok(Err(keep)),
        _other => Err(TestError::UnexpectedDecision),
    }
}

// r[verify memory_policy.reopening]
#[test]
fn a_resolution_reopens_when_current_policy_no_longer_selects_its_claim() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        KeepOpenDecision, KeepOpenReason, ReopenReason, ResolverCapability,
    };

    let policy = support::policy()?;
    // The left claim wins three supports to one; the policy needs two.
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let resolved = resolved_state(&policy, &claims)?;
    let actor = support::actor(vec![ResolverCapability::Reopen]);
    let current = Err(KeepOpenDecision {
        reason: KeepOpenReason::ResolutionStillCurrent,
        use_excluded: false,
    });
    let changed = Ok(vec![ReopenReason::SelectionChanged]);

    // The competitor gains support. Two of three leaves the resolution current;
    // a tie makes current policy abstain, and four makes it select the competitor.
    let mut gaining = claims.clone();
    gaining[1].support.push(support::evidence(70));
    assert_eq!(reconsider(&policy, &gaining, &resolved, &actor)?, current);
    gaining[1].support.push(support::evidence(71));
    assert_eq!(reconsider(&policy, &gaining, &resolved, &actor)?, changed);
    gaining[1].support.push(support::evidence(72));
    assert_eq!(reconsider(&policy, &gaining, &resolved, &actor)?, changed);

    // Without reopening authority the changed resolution is still excluded.
    assert_eq!(
        reconsider(&policy, &gaining, &resolved, &support::actor(Vec::new()))?,
        Err(KeepOpenDecision {
            reason: KeepOpenReason::ReopeningAuthorityRequired,
            use_excluded: true,
        })
    );

    // A current counterexample now vetoes the selected claim; an expired one
    // does not.
    let mut countered = claims.clone();
    countered[0].counterexamples.push(support::evidence(99));
    assert_eq!(reconsider(&policy, &countered, &resolved, &actor)?, changed);
    countered[0].counterexamples[0].valid_until = Some(200);
    assert_eq!(reconsider(&policy, &countered, &resolved, &actor)?, current);

    // Two of the selected claim's supports move to the competitor: no evidence
    // is retracted or missing, yet the competitor now has more valid support.
    let mut shared = claims.clone();
    shared[1].support = vec![support::evidence(30), support::evidence(31)];
    let shared_resolved = resolved_state(&policy, &shared)?;
    shared[0].support = vec![support::evidence(32)];
    assert_eq!(
        reconsider(&policy, &shared, &shared_resolved, &actor)?,
        changed
    );

    // When an invalidated input also changes the selection, only that input is
    // reported.
    let mut retracted = claims.clone();
    for fact in retracted
        .iter_mut()
        .flat_map(|claim| claim.support.iter_mut())
    {
        fact.retracted =
            fact.identity == support::content(30) || fact.identity == support::content(31);
    }
    assert_eq!(
        reconsider(&policy, &retracted, &resolved, &actor)?,
        Ok(vec![ReopenReason::EvidenceRetracted])
    );
    Ok(())
}

// One evidence identity names one artifact, so every claim that lists it, as
// support or as a counterexample, must report the same facts about it.
// Otherwise a decision would read whichever claim comes first: a resolution
// reopened when the claim reporting a retraction came first, and stayed
// current when the other did.
// r[verify memory_policy.reopening]
// r[verify memory_policy.authority]
#[test]
fn claims_must_agree_on_the_facts_of_shared_evidence() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        ConflictDecision, EvidenceFact, PolicyError, ResolverCapability,
    };

    let policy = support::policy()?;
    // Both claims list evidence 31: the left as its second support, the right
    // as its only one.
    let claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    assert_eq!(claims[0].support[1], claims[1].support[0]);
    let open = support::open_state(&claims);
    let resolved = resolved_state(&policy, &claims)?;
    let actor = support::actor(vec![
        ResolverCapability::Resolve,
        ResolverCapability::Reopen,
    ]);

    let disagreements: [fn(&mut EvidenceFact); 3] = [
        |fact| fact.retracted = true,
        |fact| fact.admitted = false,
        |fact| fact.valid_until = Some(300),
    ];
    for disagree in disagreements {
        let mut disputed = claims.clone();
        disagree(&mut disputed[1].support[0]);
        let mut reversed = disputed.clone();
        reversed.reverse();
        for order in [&disputed, &reversed] {
            for state in [&open, &resolved] {
                assert_eq!(
                    decide!(&policy, order, state, &actor, 200, 92),
                    Err(PolicyError::InvalidEvidence)
                );
            }
        }
    }

    // Agreeing facts may appear in two roles: evidence that supports one claim
    // may counter the other.
    let mut countering = claims.clone();
    let first_support = countering[0].support[0];
    countering[1].counterexamples.push(first_support);
    let countering_open = support::open_state(&countering);
    let ConflictDecision::Resolve(plan) =
        decide!(&policy, &countering, &countering_open, &actor, 200, 92)?
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.effect.selected_claim, Some(support::content(10)));
    countering[1].counterexamples[0].retracted = true;
    assert_eq!(
        decide!(&policy, &countering, &countering_open, &actor, 200, 92),
        Err(PolicyError::InvalidEvidence)
    );
    Ok(())
}

// r[verify memory_policy.reopening]
#[test]
fn a_counterexample_reopens_only_under_a_vetoing_policy() -> TestResult {
    use neural_stream_memory_ir_policy_core::resolution::{
        KeepOpenDecision, KeepOpenReason, MemoryPolicy, PolicyDraft, ResolverCapability,
    };

    let lenient = MemoryPolicy::admit(PolicyDraft {
        counterexample_veto: false,
        ..support::draft()?
    })?;
    let mut claims = support::claims(support::ClaimPair {
        left_artifacts: 3,
        right_artifacts: 1,
    })?;
    let resolved = resolved_state(&lenient, &claims)?;
    claims[0].counterexamples.push(support::evidence(99));
    assert_eq!(
        reconsider(
            &lenient,
            &claims,
            &resolved,
            &support::actor(vec![ResolverCapability::Reopen])
        )?,
        Err(KeepOpenDecision {
            reason: KeepOpenReason::ResolutionStillCurrent,
            use_excluded: false,
        })
    );
    Ok(())
}
