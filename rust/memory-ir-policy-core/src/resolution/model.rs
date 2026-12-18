/// Explicit observed evidence facts supplied by a shell.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EvidenceFact {
    /// Exact evidence content identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether deterministic evidence admission passed.
    pub admitted: bool,
    /// Whether source withdrawal or invalidation retracted this evidence.
    pub retracted: bool,
    /// Exclusive evidence expiry, when one exists.
    pub valid_until: Option<i64>,
}

/// One incompatible claim and its separate decision dimensions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimFacts {
    /// Exact claim content identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact artifact family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Source authority label. This does not estimate truth.
    pub source_authority: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Source scope.
    pub source_scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Confidence estimate. It does not grant authority.
    pub confidence: neural_stream_memory_ir_contracts_core::Confidence,
    /// Current salience. It does not resolve a conflict.
    pub salience: neural_stream_memory_ir_contracts_core::Salience,
    /// Shell-observed record time.
    pub recorded_at: i64,
    /// Exclusive claim expiry, when one exists.
    pub valid_until: Option<i64>,
    /// Evidence supporting this claim.
    pub support: alloc::vec::Vec<EvidenceFact>,
    /// Evidence countering this claim.
    pub counterexamples: alloc::vec::Vec<EvidenceFact>,
}

/// Current externally observed resolver authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActorFacts {
    /// External authority-decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit resolver capabilities.
    pub capabilities: alloc::vec::Vec<super::contract::ResolverCapability>,
    /// Time at which authority was observed.
    pub observed_at: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
    /// Advisory model recommendation, which grants no authority.
    pub model_recommendation: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Open conflict state with all claim and evidence identities retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenState {
    /// Conflict content identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Retained incompatible claim identities.
    pub claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Retained evidence identities.
    pub evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Resolved conflict state. Resolution is scoped, not outside-world truth.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolutionState {
    /// Resolution artifact identity.
    pub artifact_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Conflict content identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Selected claim identity.
    pub selected_claim: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Every retained incompatible claim.
    pub claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact evidence used by the decision.
    pub evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Policy identity used by the decision.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exclusive validity bound for this resolution.
    ///
    /// It is the earliest of the policy temporal bound, the instant the
    /// selected claim becomes older than the policy's maximum age, the claim
    /// expiry, and the expiry of support evidence that is still valid at
    /// decision time. Already expired support contributes no support and never
    /// bounds it.
    pub valid_until: i64,
}

/// Explicit abstention state with retained inputs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbstentionState {
    /// Abstention artifact identity.
    pub artifact_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Conflict content identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Every retained incompatible claim.
    pub claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Every retained evidence identity.
    pub evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Policy identity used by the decision.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Why policy abstained.
    pub reason: AbstentionReason,
}

/// Reopened state after a prior resolution became invalid for further use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReopenedState {
    /// Reopening artifact identity.
    pub artifact_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Conflict content identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior resolution artifact retained for lineage.
    pub prior_resolution: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Every retained incompatible claim.
    pub claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Every retained evidence identity.
    pub evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Current policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Deterministic reopening reasons.
    pub reasons: alloc::vec::Vec<ReopenReason>,
}

/// Explicit conflict state machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConflictState {
    /// Conflict has not been resolved.
    Open(OpenState),
    /// Conflict has one scoped resolution artifact.
    Resolved(ResolutionState),
    /// Policy evaluated the conflict and abstained.
    Abstained(AbstentionState),
    /// A prior resolution became invalid for use.
    Reopened(ReopenedState),
}

impl ConflictState {
    /// Return the conflict identity retained by every state.
    #[must_use]
    pub const fn conflict_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        match self {
            Self::Open(state) => state.conflict_identity,
            Self::Resolved(state) => state.conflict_identity,
            Self::Abstained(state) => state.conflict_identity,
            Self::Reopened(state) => state.conflict_identity,
        }
    }

    /// Return the prior transition artifact identity, when one exists.
    #[must_use]
    pub const fn transition_artifact_identity(
        &self,
    ) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
        match self {
            Self::Open(_) => None,
            Self::Resolved(state) => Some(state.artifact_identity),
            Self::Abstained(state) => Some(state.artifact_identity),
            Self::Reopened(state) => Some(state.artifact_identity),
        }
    }

    /// Return every retained incompatible claim identity.
    #[must_use]
    pub fn claims(&self) -> &[neural_stream_memory_ir_contracts_core::ContentIdentity] {
        match self {
            Self::Open(state) => state.claims.as_slice(),
            Self::Resolved(state) => state.claims.as_slice(),
            Self::Abstained(state) => state.claims.as_slice(),
            Self::Reopened(state) => state.claims.as_slice(),
        }
    }

    /// Return the prior resolution a reopened state excluded from use, when
    /// one exists.
    #[must_use]
    pub(crate) const fn excluded_resolution(
        &self,
    ) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
        match self {
            Self::Reopened(state) => Some(state.prior_resolution),
            Self::Open(_) | Self::Resolved(_) | Self::Abstained(_) => None,
        }
    }

    /// Return the policy identity a prior decision recorded, when one exists.
    #[must_use]
    pub(crate) const fn policy_identity(
        &self,
    ) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
        match self {
            Self::Open(_) => None,
            Self::Resolved(state) => Some(state.policy_identity),
            Self::Abstained(state) => Some(state.policy_identity),
            Self::Reopened(state) => Some(state.policy_identity),
        }
    }

    /// Return every evidence identity the state records.
    #[must_use]
    pub(crate) fn evidence(&self) -> &[neural_stream_memory_ir_contracts_core::ContentIdentity] {
        match self {
            Self::Open(state) => state.evidence.as_slice(),
            Self::Resolved(state) => state.evidence.as_slice(),
            Self::Abstained(state) => state.evidence.as_slice(),
            Self::Reopened(state) => state.evidence.as_slice(),
        }
    }
}

/// Deterministic reason for abstention.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AbstentionReason {
    /// No claim met minimum support.
    InsufficientSupport,
    /// Several claims had equal maximum support.
    EqualSupport,
    /// Valid counterexamples vetoed otherwise supported claims.
    CounterexampleVeto,
    /// No claim came from an admitted source scope.
    NoAdmittedSource,
}

/// Deterministic invalidation reason for reopening.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReopenReason {
    /// Evidence used by the resolution was retracted.
    EvidenceRetracted,
    /// Evidence used by the resolution is absent or no longer admitted, or the
    /// resolution records no evidence, or, under its unchanged policy, fewer
    /// distinct evidence identities than that policy's minimum support.
    SupportInvalidated,
    /// Resolution, claim, or evidence validity expired.
    TemporalExpiry,
    /// Current validated policy differs from the resolution policy.
    PolicyDrift,
    /// The resolution's own evidence, claim, policy, and validity all still
    /// hold, but current policy no longer selects its claim from the current
    /// claims: a counterexample now vetoes it, or another claim's valid
    /// support now matches or exceeds its own. Reported only when no other
    /// reason applies.
    SelectionChanged,
}

/// Why a conflict remains unavailable without a state transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeepOpenReason {
    /// Current resolver authority is absent or expired.
    ResolverAuthorityRequired,
    /// Reopening is required but current reopening authority is absent.
    ReopeningAuthorityRequired,
    /// Existing resolution remains current: its inputs hold and current policy
    /// still selects its claim.
    ResolutionStillCurrent,
}

/// Repository status requested by a conflict transition plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlannedStatus {
    /// Publish one scoped resolution artifact.
    Resolved,
    /// Publish one abstention artifact.
    Abstained,
    /// Publish one reopening artifact and exclude the prior resolution.
    Reopened,
}

/// Pure repository effect plan. It does not prove a write or publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictEffectPlan {
    /// New transition artifact identity supplied by the shell.
    pub artifact_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact conflict identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// All retained claim identities.
    pub retained_claims: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// All retained evidence identities.
    pub retained_evidence: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Selected claim for a resolution only.
    pub selected_claim: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Requested repository status.
    pub status: PlannedStatus,
    /// Event content identity.
    pub event_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority decision required by the shell.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Always false in the functional core.
    pub effect_observed: bool,
}

/// One admitted conflict transition and its next explicit state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitionPlan {
    /// New conflict state.
    pub next_state: ConflictState,
    /// Repository effect plan.
    pub effect: ConflictEffectPlan,
}

/// Conflict remains unavailable without executing an effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeepOpenDecision {
    /// Why no state transition was planned.
    pub reason: KeepOpenReason,
    /// True when the conflict must remain excluded from authoritative use.
    pub use_excluded: bool,
}

/// Pure conflict-policy decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConflictDecision {
    /// Produce a scoped resolution artifact.
    Resolve(TransitionPlan),
    /// Produce an explicit abstention artifact.
    Abstain(TransitionPlan),
    /// Reopen an invalid prior resolution.
    Reopen(TransitionPlan),
    /// Keep the conflict unavailable without an effect.
    KeepOpen(KeepOpenDecision),
}

/// Complete explicit decision request.
pub struct ConflictRequest<'a> {
    /// Current validated policy.
    pub policy: &'a super::contract::MemoryPolicy,
    /// Exact identity expected by the caller, or absent.
    pub policy_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact conflict identity.
    pub conflict_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior explicit state.
    pub prior_state: &'a ConflictState,
    /// Current incompatible claim facts.
    pub claims: &'a [ClaimFacts],
    /// Current actor authority facts.
    pub actor: &'a ActorFacts,
    /// Explicit current time.
    pub current_time: Option<i64>,
    /// New transition artifact identity.
    pub transition_artifact_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// New event identity.
    pub event_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}
