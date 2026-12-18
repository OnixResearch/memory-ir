mod support;

#[test]
fn unauthenticated_expired_and_wrong_scope_sources_are_rejected() -> support::TestResult {
    let role = neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion;
    let mut unauthenticated = support::command(role)?;
    unauthenticated.source.authenticated = false;
    unauthenticated.source.authentication_identity = None;
    let mut expired = support::command(role)?;
    expired.authority.valid_until = 110;
    let mut wrong_scope = support::command(role)?;
    wrong_scope.authority.allowed_roles =
        vec![neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation];
    let decisions = [
        neural_stream_memory_ir_core::admission::decide(unauthenticated, support::policy()),
        neural_stream_memory_ir_core::admission::decide(expired, support::policy()),
        neural_stream_memory_ir_core::admission::decide(wrong_scope, support::policy()),
    ];
    assert!(matches!(
        decisions[0],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::SourceUnauthenticated
    ));
    assert!(matches!(
        decisions[1],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::AuthorityExpired
    ));
    assert!(matches!(
        decisions[2],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::AuthorityDenied
    ));
    Ok(())
}

#[test]
fn stale_future_and_duplicate_provenance_are_rejected() -> support::TestResult {
    let role = neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation;
    let mut stale = support::command(role)?;
    stale.time.captured_at = Some(-2_000);
    let mut future = support::command(role)?;
    future.time.captured_at = Some(121);
    let mut duplicate = support::command(role)?;
    duplicate.provenance.push(support::identity(70));
    let mut reversed = support::command(role)?;
    // An empty interval runs backward under the half-open rule; it starts before
    // the future-skew limit so only the reversal check can refuse it.
    reversed.time.valid_time.from = Some(100);
    reversed.time.valid_time.until = Some(100);
    let decisions = [
        neural_stream_memory_ir_core::admission::decide(stale, support::policy()),
        neural_stream_memory_ir_core::admission::decide(future, support::policy()),
        neural_stream_memory_ir_core::admission::decide(duplicate, support::policy()),
        neural_stream_memory_ir_core::admission::decide(reversed, support::policy()),
    ];
    assert!(matches!(
        decisions[0],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::InvalidTime
    ));
    assert!(matches!(
        decisions[1],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::InvalidTime
    ));
    assert!(matches!(
        decisions[2],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::DuplicateProvenance
    ));
    assert!(matches!(
        decisions[3],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::InvalidTime
    ));
    Ok(())
}

// An authority must grant both actions, cover the record instant strictly inside
// its window, and end its window strictly after it began.
#[test]
fn authority_must_grant_both_actions_and_keep_a_forward_window() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, EvidenceInputRole, RejectedEvidence, Rejection,
    };

    let reason =
        |adjust: fn(&mut neural_stream_memory_ir_core::admission::AdmitEvidenceCommand)| {
            let mut command = support::command(EvidenceInputRole::Assertion).unwrap();
            adjust(&mut command);
            match decide(command, support::policy()) {
                Decision::Reject(RejectedEvidence { reason, .. }) => Some(reason),
                _ => None,
            }
        };

    for adjust in [
        (|command: &mut neural_stream_memory_ir_core::admission::AdmitEvidenceCommand| {
            command.authority.can_admit = false;
        }) as fn(&mut neural_stream_memory_ir_core::admission::AdmitEvidenceCommand),
        |command: &mut neural_stream_memory_ir_core::admission::AdmitEvidenceCommand| {
            command.authority.can_persist = false;
        },
    ] {
        assert_eq!(reason(adjust), Some(Rejection::AuthorityDenied));
    }

    // A collapsed window admits no record instant; the refusal is reachable only
    // through the record bound, which is why it is asserted here as behaviour.
    assert_eq!(
        reason(|command| {
            command.authority.valid_until = command.authority.observed_at;
            command.time.recorded_at = Some(command.authority.observed_at);
            command.time.captured_at = Some(command.authority.observed_at);
        }),
        Some(Rejection::AuthorityExpired)
    );
    Ok(())
}

// Duplicate authority roles are denied even when the scope is within its size limit.
#[test]
fn duplicate_authority_roles_are_denied() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut command = support::command(EvidenceInputRole::Assertion)?;
    command.authority.allowed_roles =
        vec![EvidenceInputRole::Assertion, EvidenceInputRole::Assertion];
    assert!(matches!(
        decide(command, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::AuthorityDenied
    ));
    Ok(())
}

// The all-zero digest means absent, so an authority whose decision identity is
// all zeros is refused even though its window and the record instant are
// current. Nothing else in the command-shape checks covers this identity.
#[test]
fn an_absent_authority_decision_identity_is_refused() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut command = support::command(EvidenceInputRole::Assertion)?;
    command.authority.decision_identity = support::identity(0);
    assert!(matches!(
        decide(command, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::AuthorityExpired
    ));
    Ok(())
}

// Authority observations are inclusive at their start, but future observations are refused.
#[test]
fn authority_record_time_boundaries_are_exact() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut at_start = support::command(EvidenceInputRole::Assertion)?;
    at_start.time.recorded_at = Some(at_start.authority.observed_at);
    at_start.time.captured_at = Some(at_start.authority.observed_at);
    assert!(matches!(
        decide(at_start, support::policy()),
        Decision::Accept(_)
    ));

    let mut before_start = support::command(EvidenceInputRole::Assertion)?;
    before_start.authority.observed_at = 120;
    assert!(matches!(
        decide(before_start, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::AuthorityExpired
    ));
    Ok(())
}

// Four distinct allowed roles remain valid, while a zero future-skew policy is valid.
#[test]
fn authority_scope_and_zero_skew_boundaries_are_inclusive() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole};

    let mut four_roles = support::command(EvidenceInputRole::Assertion)?;
    four_roles.authority.allowed_roles = vec![
        EvidenceInputRole::Assertion,
        EvidenceInputRole::Observation,
        EvidenceInputRole::Execution,
        EvidenceInputRole::DerivedSummary,
    ];
    assert!(matches!(
        decide(four_roles, support::policy()),
        Decision::Accept(_)
    ));

    let command = support::command(EvidenceInputRole::Assertion)?;
    let mut zero_skew = support::policy();
    zero_skew.max_future_skew_seconds = 0;
    assert!(matches!(decide(command, zero_skew), Decision::Accept(_)));
    Ok(())
}

// A zero provenance identity is rejected independently of duplicate detection.
#[test]
fn absent_provenance_identity_is_rejected() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut command = support::command(EvidenceInputRole::Assertion)?;
    command.provenance = vec![support::identity(0)];
    assert!(matches!(
        decide(command, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::DuplicateProvenance
    ));
    Ok(())
}

// Input age and future-time limits accept equality, but a valid-time start beyond the limit does not.
#[test]
fn input_time_limits_have_exact_inclusive_boundaries() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut age_at_limit = support::command(EvidenceInputRole::Assertion)?;
    age_at_limit.time.captured_at = Some(-890);
    assert!(matches!(
        decide(age_at_limit, support::policy()),
        Decision::Accept(_)
    ));

    let mut captured_at_limit = support::command(EvidenceInputRole::Assertion)?;
    captured_at_limit.time.captured_at = Some(120);
    assert!(matches!(
        decide(captured_at_limit, support::policy()),
        Decision::Accept(_)
    ));

    let mut valid_from_at_limit = support::command(EvidenceInputRole::Assertion)?;
    valid_from_at_limit.time.valid_time.from = Some(120);
    assert!(matches!(
        decide(valid_from_at_limit, support::policy()),
        Decision::Accept(_)
    ));

    let mut valid_from_after_limit = support::command(EvidenceInputRole::Assertion)?;
    valid_from_after_limit.time.valid_time.from = Some(121);
    assert!(matches!(
        decide(valid_from_after_limit, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::InvalidTime
    ));
    Ok(())
}
