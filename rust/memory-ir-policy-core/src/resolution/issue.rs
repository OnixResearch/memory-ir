/// Deterministic policy or conflict-request rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicyError {
    /// Source-scope collection is empty or over its bound.
    InvalidSourceScopes,
    /// Temporal age is zero, negative, or over the reviewed bound.
    InvalidTemporalBound,
    /// Minimum support is zero or over its bound.
    InvalidSupportBound,
    /// Policy would permit arbitrary selection instead of abstention.
    UnsafeDecisionPolicy,
    /// Policy omits a required reopening trigger.
    UnsafeReopeningPolicy,
    /// Policy contains a duplicate source scope.
    DuplicatePolicyValue,
    /// Resolver capability set omits resolve or reopen, or repeats a
    /// capability.
    InvalidResolverCapabilities,
    /// Request omitted the exact policy identity or named the all-zero
    /// absent identity.
    MissingPolicyIdentity,
    /// A conflict, claim, evidence, transition, event, authority-decision, or
    /// prior-transition identity is the all-zero absent identity.
    MissingIdentity,
    /// Request policy identity does not match current validated policy.
    PolicyIdentityMismatch,
    /// Current time was not supplied explicitly.
    MissingCurrentTime,
    /// Conflict request contains too few, too many, or duplicate claims, or a
    /// claim whose identity is the conflict identity.
    InvalidClaims,
    /// A claim contains duplicate or over-limit evidence identities, or lists
    /// its own identity, the conflict identity, the prior transition identity,
    /// or the resolution a reopened prior state excluded as support or as a
    /// counterexample, or two claims report different facts for one evidence
    /// identity.
    InvalidEvidence,
    /// Prior state belongs to another conflict identity.
    ConflictIdentityMismatch,
    /// Current claim identities do not match the retained conflict cohort.
    StateClaimMismatch,
    /// The new transition artifact and event identities are equal, or one of
    /// them reuses the conflict, a claim, an evidence, the policy, the
    /// authority-decision, or the prior transition identity, a policy or
    /// evidence identity the prior state records, or the resolution a
    /// reopened prior state excluded; or the prior transition identity reuses
    /// the conflict, a claim, the policy, the prior state's own policy, or the
    /// authority-decision identity.
    TransitionIdentityConflict,
    /// The policy or authority-decision identity is the conflict, a claim, or
    /// an evidence identity, or the two are equal.
    RoleIdentityConflict,
    /// A temporal validity bound cannot be represented.
    TemporalOverflow,
}
