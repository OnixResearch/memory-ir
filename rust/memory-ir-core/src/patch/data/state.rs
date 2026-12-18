/// Current artifact fact supplied by the repository shell.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ArtifactFact {
    /// Exact artifact identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact artifact family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Whether the artifact is active in the parent epoch.
    pub active: bool,
}

/// Current admitted evidence fact supplied by the evidence shell.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EvidenceFact {
    /// Exact evidence identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Admitted source role.
    pub role: super::EvidenceRole,
    /// Whether deterministic admission passed.
    pub admitted: bool,
    /// Whether this evidence was retracted.
    pub retracted: bool,
    /// Exclusive validity bound when present.
    pub valid_until: Option<i64>,
}

/// Current proposal-only authority facts supplied by an adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalAuthorityFacts {
    /// External authority decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether candidate proposal is permitted.
    pub can_propose: bool,
    /// Exact families the actor can propose.
    pub allowed_families:
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily>,
    /// Observation time.
    pub observed_at: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
}

/// Complete deterministic validation context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationContext {
    /// Current repository epoch.
    pub current_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Current artifacts in the bounded validation view.
    pub artifacts: alloc::vec::Vec<ArtifactFact>,
    /// Current evidence in the bounded validation view.
    pub evidence: alloc::vec::Vec<EvidenceFact>,
    /// Current proposal-only authority.
    pub authority: ProposalAuthorityFacts,
}

/// Exact admitted target binding.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TargetBinding {
    /// Target family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Existing or declared-new identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Changed surface.
    pub surface: super::ChangedSurface,
    /// Expected semantic result.
    pub expected: super::ExpectedEffect,
    /// Whether the identity is declared new.
    pub is_new: bool,
}

/// One validated candidate operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateOperation {
    /// Operation kind.
    pub kind: super::OperationKind,
    /// Exact target when the operation changes a target.
    pub target: Option<TargetBinding>,
    /// Explicit semantic evidence.
    pub evidence: super::SemanticEvidence,
    /// Exact dependencies.
    pub dependencies: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Explicit abstention reason when applicable.
    pub abstention: Option<super::AbstentionReason>,
}

/// Validated proposal-only patch. It contains no persistence authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// Candidate identity.
    pub identity: crate::patch::ProposalIdentity,
    /// Proposer model identity.
    pub model: crate::patch::ModelIdentity,
    /// Replaceable proposer family.
    pub family: super::ModelFamily,
    /// Compiler identity.
    pub compiler: crate::patch::CompilerIdentity,
    /// Policy identity.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable repository parent.
    pub parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Frozen untrusted note inputs.
    pub input_notes: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Validated operations.
    pub operations: alloc::vec::Vec<CandidateOperation>,
}

impl Candidate {
    /// A candidate patch never grants promotion authority.
    #[must_use]
    pub const fn has_promotion_authority(&self) -> bool {
        false
    }
}

/// Deterministic validation stage recorded in a plan.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ValidationCheck {
    /// Shape and bounds.
    Schema,
    /// Exact identities and duplicates.
    Identity,
    /// Admitted provenance.
    Provenance,
    /// Bitemporal and epoch facts.
    Temporal,
    /// Exact dependencies.
    Dependency,
    /// Conflict preservation.
    Conflict,
    /// Current external proposal authority.
    Authority,
    /// Proposal-only capability restriction.
    Capability,
    /// Exact target rules.
    Target,
}

/// Pure validation output. No transaction has begun.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationPlan {
    /// Validated candidate patch.
    pub candidate: Candidate,
    /// All checks that passed.
    pub checks: alloc::vec::Vec<ValidationCheck>,
    /// Always false until an external promotion decision.
    pub transaction_begun: bool,
}

/// One untrusted buffered note at a repository epoch.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BufferedNote {
    /// Note identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Epoch that received the note.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Shell-observed record time.
    pub recorded_at: i64,
}

/// Request to consolidate a frozen note buffer after an epoch boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsolidationRequest {
    /// Epoch whose notes were frozen.
    pub closed_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Time at which the boundary closed.
    pub boundary_closed_at: i64,
    /// Current explicit time.
    pub current_time: i64,
    /// Frozen untrusted notes.
    pub notes: alloc::vec::Vec<BufferedNote>,
    /// Untrusted proposer output.
    pub proposal: super::ProposalDraft,
    /// Deterministic validation context.
    pub validation: ValidationContext,
}

/// Bounded request shared by every model-family adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelRequest {
    /// Replaceable proposer family.
    pub family: super::ModelFamily,
    /// Immutable repository parent.
    pub parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Admitted context identities only.
    pub context: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Families the proposer may target.
    pub available_families:
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily>,
    /// Maximum input identities.
    pub input_limit: neural_stream_memory_ir_contracts_core::ItemCount,
    /// Maximum output operations.
    pub operation_limit: neural_stream_memory_ir_contracts_core::ItemCount,
}
