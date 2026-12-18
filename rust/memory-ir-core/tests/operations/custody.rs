const NOW_MS: u64 = 10_000;

fn claim() -> neural_stream_memory_ir_core::operations::Claim {
    neural_stream_memory_ir_core::operations::Claim {
        effect: neural_stream_memory_ir_core::operations::Effect::Sign,
        subject: super::support::id(70),
        policy: super::support::id(200),
        now_ms: NOW_MS,
        credential: neural_stream_memory_ir_core::operations::Credential {
            actor: super::support::id(71),
            service: neural_stream_memory_ir_core::operations::Service::Signer,
            capabilities: vec![neural_stream_memory_ir_core::operations::Effect::Sign],
        },
        revocation: neural_stream_memory_ir_core::operations::Revocation::Observed(
            neural_stream_memory_ir_core::operations::Feed {
                observed_at_ms: 9_500,
                is_actor_revoked: false,
                is_key_revoked: false,
            },
        ),
        key: neural_stream_memory_ir_core::operations::KeyFacts {
            key: super::support::id(72),
            state: neural_stream_memory_ir_core::operations::KeyState::Available,
            is_external: true,
        },
        authority: neural_stream_memory_ir_core::operations::AuthorityPolicy {
            current_policy: super::support::id(200),
            max_revocation_age_ms: 1_000,
        },
    }
}

fn feed(observed_at_ms: u64) -> neural_stream_memory_ir_core::operations::Revocation {
    neural_stream_memory_ir_core::operations::Revocation::Observed(
        neural_stream_memory_ir_core::operations::Feed {
            observed_at_ms,
            is_actor_revoked: false,
            is_key_revoked: false,
        },
    )
}

// r[verify memory_operations.authority]
#[test]
fn current_authority_and_fresh_revocation_permit_one_signing_request() -> super::support::TestResult
{
    let deployment = super::support::deployment()?;
    let permit = neural_stream_memory_ir_core::operations::admit_protected(&deployment, &claim())
        .map_err(|_error| "current claim must be permitted")?;
    assert_eq!(permit.key(), super::support::id(72));
    assert_eq!(permit.subject(), super::support::id(70));
    assert_eq!(permit.revocation_age_ms(), 500);
    let mut boundary = claim();
    boundary.revocation = feed(NOW_MS.saturating_sub(1_000));
    assert!(
        neural_stream_memory_ir_core::operations::admit_protected(&deployment, &boundary).is_ok()
    );
    Ok(())
}

// r[verify memory_operations.authority]
#[test]
fn stale_unknown_and_future_revocation_fail_closed_before_signing() -> super::support::TestResult {
    let deployment = super::support::deployment()?;
    assert!(
        neural_stream_memory_ir_core::operations::admit_protected(&deployment, &claim()).is_ok()
    );
    let mut stale = claim();
    stale.revocation = feed(NOW_MS.saturating_sub(1_001));
    let mut unknown = claim();
    unknown.revocation = neural_stream_memory_ir_core::operations::Revocation::Unknown;
    let mut future = claim();
    future.revocation = feed(NOW_MS.saturating_add(1));
    let outcomes = [stale, unknown, future]
        .map(|row| neural_stream_memory_ir_core::operations::admit_protected(&deployment, &row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::StaleRevocation),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::UnknownRevocation),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::FutureRevocation),
        ]
    );
    Ok(())
}

// r[verify memory_operations.authority]
#[test]
fn stale_policy_lost_key_and_internal_key_are_denied() -> super::support::TestResult {
    let deployment = super::support::deployment()?;
    assert!(
        neural_stream_memory_ir_core::operations::admit_protected(&deployment, &claim()).is_ok()
    );
    let mut stale_policy = claim();
    stale_policy.policy = super::support::id(199);
    let mut lost = claim();
    lost.key.state = neural_stream_memory_ir_core::operations::KeyState::Lost;
    let mut internal = claim();
    internal.key.is_external = false;
    let mut revoked_key = claim();
    revoked_key.revocation = neural_stream_memory_ir_core::operations::Revocation::Observed(
        neural_stream_memory_ir_core::operations::Feed {
            observed_at_ms: 9_900,
            is_actor_revoked: false,
            is_key_revoked: true,
        },
    );
    let outcomes = [stale_policy, lost, internal, revoked_key]
        .map(|row| neural_stream_memory_ir_core::operations::admit_protected(&deployment, &row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::StalePolicy),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::KeyLost),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::KeyNotExternal),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::KeyRevoked),
        ]
    );
    let mut state_revoked = claim();
    state_revoked.key.state = neural_stream_memory_ir_core::operations::KeyState::Revoked;
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_protected(&deployment, &state_revoked)
            .err(),
        Some(neural_stream_memory_ir_core::operations::AuthorityDenial::KeyRevoked)
    );
    Ok(())
}

// r[verify memory_operations.authority]
#[test]
fn untrusted_service_revoked_actor_and_missing_capability_are_denied() -> super::support::TestResult
{
    let deployment = super::support::deployment()?;
    assert!(
        neural_stream_memory_ir_core::operations::admit_protected(&deployment, &claim()).is_ok()
    );
    let mut model = claim();
    model.credential.service = neural_stream_memory_ir_core::operations::Service::Proposer;
    let mut revoked = claim();
    revoked.revocation = neural_stream_memory_ir_core::operations::Revocation::Observed(
        neural_stream_memory_ir_core::operations::Feed {
            observed_at_ms: 9_900,
            is_actor_revoked: true,
            is_key_revoked: false,
        },
    );
    let mut incapable = claim();
    incapable.credential.capabilities.clear();
    let outcomes = [model, revoked, incapable]
        .map(|row| neural_stream_memory_ir_core::operations::admit_protected(&deployment, &row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::ServiceNotTrusted),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::ActorRevoked),
            Some(neural_stream_memory_ir_core::operations::AuthorityDenial::MissingCapability),
        ]
    );
    Ok(())
}

// A permit names its subject, actor, key, and policy, so none may be the absent
// digest. A request naming the absent policy that the authority also names
// still has no current policy.
#[test]
fn an_absent_subject_actor_key_or_policy_permits_nothing() -> super::support::TestResult {
    use neural_stream_memory_ir_core::operations::{admit_protected, AuthorityDenial};

    let deployment = super::support::deployment()?;
    assert!(admit_protected(&deployment, &claim()).is_ok());
    let mut subject = claim();
    subject.subject = super::support::id(0);
    let mut actor = claim();
    actor.credential.actor = super::support::id(0);
    let mut key = claim();
    key.key.key = super::support::id(0);
    let mut policy = claim();
    policy.policy = super::support::id(0);
    policy.authority.current_policy = super::support::id(0);
    let outcomes = [subject, actor, key, policy].map(|row| admit_protected(&deployment, &row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(AuthorityDenial::UnboundIdentity),
            Some(AuthorityDenial::UnboundIdentity),
            Some(AuthorityDenial::UnboundIdentity),
            Some(AuthorityDenial::StalePolicy),
        ]
    );
    Ok(())
}
