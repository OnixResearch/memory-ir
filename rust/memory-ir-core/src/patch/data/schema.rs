/// Replaceable proposer family behind the common adapter contract.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ModelFamily {
    /// Gated recurrent unit.
    Gru,
    /// Generic recurrent model.
    Recurrent,
    /// State-space model.
    StateSpace,
    /// RWKV model.
    Rwkv,
    /// Large language model.
    LanguageModel,
    /// Deterministic symbolic proposer.
    Symbolic,
    /// Bounded ensemble.
    Ensemble,
}

/// Typed proposal operation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum OperationKind {
    /// Add one declared new artifact.
    Add,
    /// Update one exact artifact through a new version.
    Update,
    /// Supersede one exact artifact.
    Supersede,
    /// Preserve an unresolved incompatibility.
    PreserveConflict,
    /// Propose one symbolic rule.
    ProposeRule,
    /// Propose one typed skill.
    ProposeSkill,
    /// Request bounded adapter training.
    RequestTraining,
    /// Make no semantic change.
    Noop,
    /// Abstain with an explicit reason.
    Abstain,
}

/// Exact artifact surface affected by an operation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ChangedSurface {
    /// Primary payload content.
    Content,
    /// Typed relationships.
    Relationships,
    /// Lifecycle status.
    Status,
    /// Valid-time facts.
    ValidTime,
    /// Training contract.
    TrainingContract,
    /// No surface changes.
    None,
}

/// Expected semantic result. This is not an observed effect.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ExpectedEffect {
    /// Create one candidate artifact.
    CreateCandidate,
    /// Create a replacement version for an existing artifact.
    ReplaceVersion,
    /// Mark an exact predecessor as superseded in a future transaction.
    SupersedeTarget,
    /// Preserve incompatible claims as conflict.
    PreserveConflict,
    /// Create a candidate training request.
    RequestTraining,
    /// No repository effect.
    NoEffect,
}

/// Why a proposer abstained.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AbstentionReason {
    /// Admitted support was insufficient.
    InsufficientSupport,
    /// Counterexamples prevented a safe proposal.
    CounterexampleConflict,
    /// The exact target was unavailable.
    TargetUnavailable,
    /// Uncertainty exceeded policy.
    UncertaintyTooHigh,
}

/// Source role retained for one evidence identity.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EvidenceRole {
    /// Direct observation.
    Observation,
    /// Source assertion.
    Assertion,
    /// Shell-observed execution.
    Execution,
    /// Derived summary linked to admitted evidence.
    DerivedSummary,
    /// Untrusted model note. This cannot support a semantic proposal.
    ModelNote,
}

/// One proposal evidence reference.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EvidenceReference {
    /// Exact evidence identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit source role.
    pub role: EvidenceRole,
}

/// Support, counterexamples, contradictions, and uncertainty remain separate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticEvidence {
    /// Admitted supporting evidence.
    pub support: alloc::vec::Vec<EvidenceReference>,
    /// Admitted counterexamples.
    pub counterexamples: alloc::vec::Vec<EvidenceReference>,
    /// Admitted contradiction evidence.
    pub contradictions: alloc::vec::Vec<EvidenceReference>,
    /// Explicit uncertainty in parts per million.
    pub uncertainty_ppm: u32,
}

/// Untrusted target selection before exact admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TargetSelector {
    /// No target for no-op or abstention.
    None,
    /// One exact current artifact.
    Exact {
        /// Required artifact family.
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
        /// Existing artifact identity.
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Changed surface.
        surface: ChangedSurface,
        /// Expected result.
        expected: ExpectedEffect,
    },
    /// One declared new identity.
    DeclaredNew {
        /// New artifact family.
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
        /// New artifact identity.
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Changed surface.
        surface: ChangedSurface,
        /// Expected result.
        expected: ExpectedEffect,
    },
    /// Forbidden broad selection.
    AllRelated {
        /// Requested family.
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    },
}

/// One untrusted operation emitted by a proposer adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationDraft {
    /// Operation kind.
    pub kind: OperationKind,
    /// Target request.
    pub target: TargetSelector,
    /// Explicit semantic evidence.
    pub evidence: SemanticEvidence,
    /// Exact dependency identities.
    pub dependencies: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Abstention reason only for an abstention operation.
    pub abstention: Option<AbstentionReason>,
}

/// Complete model-neutral proposal emitted by an adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalDraft {
    /// Candidate identity supplied by the shell.
    pub identity: crate::patch::ProposalIdentity,
    /// Exact proposer model identity.
    pub model: crate::patch::ModelIdentity,
    /// Replaceable model family.
    pub family: ModelFamily,
    /// Exact compiler identity.
    pub compiler: crate::patch::CompilerIdentity,
    /// Exact policy identity.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable repository parent.
    pub parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Frozen note identities used by consolidation.
    pub input_notes: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Bounded operations.
    pub operations: alloc::vec::Vec<OperationDraft>,
}
