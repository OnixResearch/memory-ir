/// One source-authority and scope pair admitted by policy.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SourceScope {
    /// Source authority label.
    pub authority: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Scope label.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
}

/// Borrowed source authority and scope used for policy lookup.
#[derive(Clone, Copy)]
pub struct SourceScopeRef<'a> {
    /// Source authority label.
    pub authority: &'a str,
    /// Source scope label.
    pub scope: &'a str,
}

/// Resolver capabilities remain separate from source authority and evidence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ResolverCapability {
    /// Resolve an open, reopened, or abstained conflict.
    Resolve,
    /// Reopen a prior resolution after invalidation.
    Reopen,
}

/// Reviewed conflict grouping rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictGrouping {
    /// Inputs must bind one exact conflict identity.
    ExplicitConflictIdentity,
}

/// Reviewed claim equivalence rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimEquivalence {
    /// Family, authority scope, and content identity must all match.
    ExactFamilyScopeAndContent,
}

/// Stable ordering rule. It does not break equal-support ties.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StableOrdering {
    /// Sort by claim content identity bytes in ascending order.
    ClaimContentBlake3Ascending,
}

/// Validated minimum number of distinct support artifacts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SupportCount(u16);

impl SupportCount {
    /// Validate a nonzero bounded support count.
    pub const fn from_count(value: u16) -> Result<Self, super::issue::PolicyError> {
        if value == 0 || value > 64 {
            return Err(super::issue::PolicyError::InvalidSupportBound);
        }
        Ok(Self(value))
    }

    /// Return the validated artifact count.
    #[must_use]
    pub const fn count(self) -> u16 {
        self.0
    }
}

/// Untrusted decoded policy before domain validation.
pub struct PolicyDraft {
    /// Exact identity of deterministic exported policy bytes.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Admitted source-authority scopes.
    pub source_scopes: alloc::vec::Vec<SourceScope>,
    /// Maximum age of a claim or support fact in seconds.
    pub max_age_seconds: i64,
    /// Require callers to supply current time.
    pub require_current_time: bool,
    /// Conflict grouping policy.
    pub grouping: ConflictGrouping,
    /// Claim equivalence policy.
    pub equivalence: ClaimEquivalence,
    /// Minimum valid support count required for resolution.
    pub minimum_support: SupportCount,
    /// Whether one valid counterexample vetoes a claim.
    pub counterexample_veto: bool,
    /// Resolver capabilities allowed by policy.
    pub resolver_capabilities: alloc::vec::Vec<ResolverCapability>,
    /// Equal valid support must abstain.
    pub abstain_on_equal_support: bool,
    /// Insufficient valid support must abstain.
    pub abstain_on_insufficient_support: bool,
    /// Retracted selected evidence reopens a resolution.
    pub reopen_on_evidence_retraction: bool,
    /// Invalid selected support reopens a resolution.
    pub reopen_on_support_invalidation: bool,
    /// Expired selected support reopens a resolution.
    pub reopen_on_temporal_expiry: bool,
    /// Incompatible policy identity reopens a resolution.
    pub reopen_on_policy_drift: bool,
    /// Stable output ordering rule.
    pub stable_ordering: StableOrdering,
}

/// Validated content-bound memory policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryPolicy {
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    source_scopes: alloc::vec::Vec<SourceScope>,
    max_age_seconds: i64,
    grouping: ConflictGrouping,
    equivalence: ClaimEquivalence,
    minimum_support: SupportCount,
    counterexample_veto: bool,
    resolver_capabilities: alloc::vec::Vec<ResolverCapability>,
    stable_ordering: StableOrdering,
}

impl MemoryPolicy {
    /// Validate reviewed exported policy before decision use.
    pub fn admit(mut draft: PolicyDraft) -> Result<Self, super::issue::PolicyError> {
        validate_draft(&draft)?;
        draft.source_scopes.sort();
        draft.resolver_capabilities.sort();
        Ok(Self {
            identity: draft.identity,
            source_scopes: draft.source_scopes,
            max_age_seconds: draft.max_age_seconds,
            grouping: draft.grouping,
            equivalence: draft.equivalence,
            minimum_support: draft.minimum_support,
            counterexample_veto: draft.counterexample_veto,
            resolver_capabilities: draft.resolver_capabilities,
            stable_ordering: draft.stable_ordering,
        })
    }

    /// Return exact generated policy identity.
    #[must_use]
    pub const fn identity(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.identity
    }

    /// Return admitted source scopes in stable order.
    #[must_use]
    pub fn source_scopes(&self) -> &[SourceScope] {
        self.source_scopes.as_slice()
    }

    /// Return maximum temporal age.
    #[must_use]
    pub const fn max_age_seconds(&self) -> i64 {
        self.max_age_seconds
    }

    /// Return exact conflict grouping policy.
    #[must_use]
    pub const fn grouping(&self) -> ConflictGrouping {
        self.grouping
    }

    /// Return exact claim equivalence policy.
    #[must_use]
    pub const fn equivalence(&self) -> ClaimEquivalence {
        self.equivalence
    }

    /// Return minimum valid support count.
    #[must_use]
    pub const fn minimum_support(&self) -> SupportCount {
        self.minimum_support
    }

    /// Return whether a valid counterexample vetoes selection.
    #[must_use]
    pub const fn counterexample_veto(&self) -> bool {
        self.counterexample_veto
    }

    /// Return permitted resolver capabilities.
    #[must_use]
    pub fn resolver_capabilities(&self) -> &[ResolverCapability] {
        self.resolver_capabilities.as_slice()
    }

    /// Return stable output ordering.
    #[must_use]
    pub const fn stable_ordering(&self) -> StableOrdering {
        self.stable_ordering
    }

    /// Return whether one exact source authority and scope is admitted.
    #[must_use]
    pub fn admits_source(&self, source: SourceScopeRef<'_>) -> bool {
        self.source_scopes.iter().any(|item| {
            item.authority.as_str() == source.authority && item.scope.as_str() == source.scope
        })
    }
}

pub(crate) fn validate_draft(draft: &PolicyDraft) -> Result<(), super::issue::PolicyError> {
    if draft.source_scopes.is_empty() || draft.source_scopes.len() > 64 {
        return Err(super::issue::PolicyError::InvalidSourceScopes);
    }
    if draft.max_age_seconds <= 0 || draft.max_age_seconds > 31_536_000 {
        return Err(super::issue::PolicyError::InvalidTemporalBound);
    }
    if !draft.require_current_time
        || !draft.abstain_on_equal_support
        || !draft.abstain_on_insufficient_support
    {
        return Err(super::issue::PolicyError::UnsafeDecisionPolicy);
    }
    validate_reopening(draft)?;
    validate_unique_values(draft)
}

pub(crate) fn validate_reopening(draft: &PolicyDraft) -> Result<(), super::issue::PolicyError> {
    let is_complete = draft.reopen_on_evidence_retraction
        && draft.reopen_on_support_invalidation
        && draft.reopen_on_temporal_expiry
        && draft.reopen_on_policy_drift;
    if !is_complete {
        return Err(super::issue::PolicyError::UnsafeReopeningPolicy);
    }
    Ok(())
}

pub(crate) fn validate_unique_values(draft: &PolicyDraft) -> Result<(), super::issue::PolicyError> {
    let mut scopes = alloc::collections::BTreeSet::new();
    if !draft.source_scopes.iter().all(|scope| scopes.insert(scope)) {
        return Err(super::issue::PolicyError::DuplicatePolicyValue);
    }
    let mut capabilities = alloc::collections::BTreeSet::new();
    if !draft
        .resolver_capabilities
        .iter()
        .all(|capability| capabilities.insert(capability))
        || !capabilities.contains(&ResolverCapability::Resolve)
        || !capabilities.contains(&ResolverCapability::Reopen)
    {
        return Err(super::issue::PolicyError::InvalidResolverCapabilities);
    }
    Ok(())
}
