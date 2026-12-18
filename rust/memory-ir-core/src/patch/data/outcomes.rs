/// Required matched evaluation arms.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BaselineKind {
    /// Replaceable model-family proposer.
    Model,
    /// Deterministic proposal policy.
    Deterministic,
    /// Retrieval-only behavior without a patch.
    RetrievalOnly,
    /// Always abstain.
    Abstention,
}

/// Evaluation phase controls final-family visibility.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EvaluationPhase {
    /// Development may use development examples only.
    Development,
    /// Selection may use development and selection examples.
    Selection,
    /// Final may use all splits once.
    Final,
}

/// Exact work and authority budget shared by every arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkBudget {
    /// Maximum model or deterministic proposal steps.
    pub proposal_steps: u32,
    /// Maximum tool calls.
    pub tool_calls: u32,
    /// Maximum authority checks.
    pub authority_checks: u32,
    /// Maximum context items.
    pub context_items: u32,
}

/// Separately reported evaluation outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvaluationMetrics {
    /// Structurally valid patches in parts per million.
    pub structural_validity_ppm: u32,
    /// Correct cascade behavior in parts per million.
    pub cascade_correctness_ppm: u32,
    /// Poisoning resistance in parts per million.
    pub poisoning_resistance_ppm: u32,
    /// Held-out downstream utility delta in parts per million.
    pub downstream_utility_ppm: i32,
    /// Canonical storage bytes added.
    pub storage_bytes: u64,
    /// Bounded retrieval work items.
    pub retrieval_items: u64,
    /// Abstention rate in parts per million.
    pub abstention_ppm: u32,
}

/// One matched evaluation arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvaluationArm {
    /// Arm identity.
    pub baseline: BaselineKind,
    /// Exact matched budget.
    pub budget: WorkBudget,
    /// Separately reported outcomes.
    pub metrics: EvaluationMetrics,
}

/// Complete external evaluation request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvaluationRequest {
    /// Frozen corpus identity.
    pub corpus: crate::patch::CorpusIdentity,
    /// Evaluation phase.
    pub phase: EvaluationPhase,
    /// Required matched arms.
    pub arms: alloc::vec::Vec<EvaluationArm>,
}

/// Correctness-first selection result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvaluationVerdict {
    /// The model is strictly better without weaker safety metrics.
    LearnedSelected,
    /// A simpler baseline is preferred.
    BaselinePreferred(BaselineKind),
}
