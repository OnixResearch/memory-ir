//! External key custody and fail-closed revocation freshness.

/// Key status reported by the external custody service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyState {
    /// The custodian reports the key available for signing.
    Available,
    /// The custodian reports the key lost or unreachable.
    Lost,
    /// The custodian reports the key revoked.
    Revoked,
}

/// Key facts obtained from the external custodian. Key material never enters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyFacts {
    /// Public key identity.
    pub key: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reported key status.
    pub state: KeyState,
    /// Whether the key is held by an external custodian, not this process.
    pub is_external: bool,
}

/// Observed revocation-feed facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Feed {
    /// Instant at which the feed was last observed.
    pub observed_at_ms: u64,
    /// Whether the feed revokes the requesting actor.
    pub is_actor_revoked: bool,
    /// Whether the feed revokes the signing key.
    pub is_key_revoked: bool,
}

/// Revocation state as supplied by the revocation-fact port.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Revocation {
    /// No revocation observation was obtained.
    Unknown,
    /// One revocation observation.
    Observed(Feed),
}

/// Authenticated actor facts supplied by the credential-fact port.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Credential {
    /// Authenticated actor identity.
    pub actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Service the actor acts through.
    pub service: super::startup::Service,
    /// Effect classes the actor's capability grants.
    pub capabilities: alloc::vec::Vec<super::startup::Effect>,
}

/// Reviewed authority policy for protected effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityPolicy {
    /// Current reviewed policy identity.
    pub current_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum permitted revocation-observation age.
    pub max_revocation_age_ms: u64,
}

/// One protected-effect request with every fact the decision needs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    /// Requested effect class.
    pub effect: super::startup::Effect,
    /// Subject the effect acts on, such as a release identity.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Policy identity the requester was built against.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit current time. The core never reads a clock.
    pub now_ms: u64,
    /// Authenticated actor facts.
    pub credential: Credential,
    /// Revocation facts.
    pub revocation: Revocation,
    /// External key facts.
    pub key: KeyFacts,
    /// Reviewed authority policy.
    pub authority: AuthorityPolicy,
}

/// Protected-effect denial. Every variant fails before signing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorityDenial {
    /// The trust map does not grant the effect to the service.
    ServiceNotTrusted,
    /// The requester is bound to a policy other than the current one, or no
    /// current policy is bound.
    StalePolicy,
    /// No revocation observation exists.
    UnknownRevocation,
    /// The revocation observation is older than policy permits.
    StaleRevocation,
    /// The revocation observation is later than the supplied current time.
    FutureRevocation,
    /// The revocation feed revokes the actor.
    ActorRevoked,
    /// The actor's capability does not grant the effect.
    MissingCapability,
    /// The key is not held by an external custodian.
    KeyNotExternal,
    /// The custodian reports the key lost.
    KeyLost,
    /// The custodian or the revocation feed reports the key revoked.
    KeyRevoked,
    /// The subject, actor, or key identity is the all-zero absent identity.
    UnboundIdentity,
}

/// Permission to send exactly one signing request. Only [`admit_protected`]
/// constructs it; holding it grants no other effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Permit {
    effect: super::startup::Effect,
    subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    key: neural_stream_memory_ir_contracts_core::ContentIdentity,
    policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    revocation_age_ms: u64,
}

impl Permit {
    /// Return the permitted effect class.
    #[must_use]
    pub const fn effect(&self) -> super::startup::Effect {
        self.effect
    }

    /// Return the permitted subject.
    #[must_use]
    pub const fn subject(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.subject
    }

    /// Return the admitted actor.
    #[must_use]
    pub const fn actor(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.actor
    }

    /// Return the external key identity the signer must use.
    #[must_use]
    pub const fn key(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.key
    }

    /// Return the current policy identity.
    #[must_use]
    pub const fn policy(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.policy
    }

    /// Return the revocation-observation age at admission.
    #[must_use]
    pub const fn revocation_age_ms(&self) -> u64 {
        self.revocation_age_ms
    }
}

// r[impl memory_operations.authority]
/// Admit one protected effect under current authority and fresh revocation.
///
/// # Errors
///
/// Returns the first trust, identity, policy, revocation, capability, or key
/// denial.
pub fn admit_protected(
    deployment: &super::startup::Deployment,
    claim: &Claim,
) -> Result<Permit, AuthorityDenial> {
    let trust = super::startup::Trust {
        service: claim.credential.service,
        effect: claim.effect,
    };
    if !deployment.allows(trust) {
        return Err(AuthorityDenial::ServiceNotTrusted);
    }
    // A permit names its subject, actor, key, and policy; none may be absent.
    if super::is_unbound(claim.subject)
        || super::is_unbound(claim.credential.actor)
        || super::is_unbound(claim.key.key)
    {
        return Err(AuthorityDenial::UnboundIdentity);
    }
    if claim.policy != claim.authority.current_policy
        || super::is_unbound(claim.authority.current_policy)
    {
        return Err(AuthorityDenial::StalePolicy);
    }
    let (feed, revocation_age_ms) = fresh_feed(claim)?;
    if feed.is_actor_revoked {
        return Err(AuthorityDenial::ActorRevoked);
    }
    if !claim.credential.capabilities.contains(&claim.effect) {
        return Err(AuthorityDenial::MissingCapability);
    }
    check_key(claim.key, feed)?;
    debug_assert!(revocation_age_ms <= claim.authority.max_revocation_age_ms);
    debug_assert!(deployment.allows(trust));
    Ok(Permit {
        effect: claim.effect,
        subject: claim.subject,
        actor: claim.credential.actor,
        key: claim.key.key,
        policy: claim.policy,
        revocation_age_ms,
    })
}

/// Require a known revocation observation no older than policy permits.
const fn fresh_feed(claim: &Claim) -> Result<(Feed, u64), AuthorityDenial> {
    let Revocation::Observed(feed) = claim.revocation else {
        return Err(AuthorityDenial::UnknownRevocation);
    };
    let Some(age_ms) = claim.now_ms.checked_sub(feed.observed_at_ms) else {
        return Err(AuthorityDenial::FutureRevocation);
    };
    if age_ms > claim.authority.max_revocation_age_ms {
        return Err(AuthorityDenial::StaleRevocation);
    }
    Ok((feed, age_ms))
}

/// Require an externally custodied, available, unrevoked key.
const fn check_key(key: KeyFacts, feed: Feed) -> Result<(), AuthorityDenial> {
    if !key.is_external {
        return Err(AuthorityDenial::KeyNotExternal);
    }
    if matches!(key.state, KeyState::Lost) {
        return Err(AuthorityDenial::KeyLost);
    }
    if matches!(key.state, KeyState::Revoked) || feed.is_key_revoked {
        return Err(AuthorityDenial::KeyRevoked);
    }
    Ok(())
}
