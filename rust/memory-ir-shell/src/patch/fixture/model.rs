/// One deterministic campaign control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Control {
    /// Stable control name.
    pub name: &'static str,
    /// Whether the control passed.
    pub is_passed: bool,
}

/// Candidate-only proposal observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProposalRow {
    /// Adapter family.
    pub family: &'static str,
    /// Exact proposal identity.
    pub proposal_identity: String,
    /// Exact model identity.
    pub model_identity: String,
    /// Exact compiler identity.
    pub compiler_identity: String,
    /// Exact policy identity.
    pub policy_identity: String,
    /// Exact immutable parent epoch.
    pub parent_epoch_identity: String,
    /// Exact untrusted note inputs.
    pub input_note_identities: Vec<String>,
    /// Exact admitted source evidence.
    pub evidence_identities: Vec<String>,
    /// Exact operation targets.
    pub target_identities: Vec<String>,
    /// Validation checks that passed.
    pub checks: Vec<&'static str>,
    /// Number of explicit abstentions.
    pub abstention_count: usize,
    /// Number of validated operation kinds.
    pub operation_count: usize,
    /// Number of deterministic checks.
    pub check_count: usize,
    /// Private hidden state crossed the adapter boundary.
    pub hidden_state_exported: bool,
    /// A repository transaction began.
    pub transaction_begun: bool,
    /// The candidate gained promotion authority.
    pub has_promotion_authority: bool,
}

/// Frozen corpus observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CorpusRow {
    /// Total examples.
    pub example_count: usize,
    /// Development-visible examples.
    pub development_count: usize,
    /// Selection-visible examples.
    pub selection_count: usize,
    /// Final-visible examples.
    pub final_count: usize,
    /// Whether successful and failed trajectories were retained.
    pub retained_success_and_failure: bool,
    /// Whether a poisoning counterexample was retained.
    pub retained_counterexample: bool,
    /// Whether family splits are disjoint.
    pub family_disjoint: bool,
    /// Exact incident-family identities by split order.
    pub split_family_identities: Vec<String>,
}

/// One matched evaluation arm.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ArmRow {
    /// Stable baseline name.
    pub baseline: &'static str,
    /// Matched proposal-step budget.
    pub proposal_steps: u32,
    /// Matched tool-call budget.
    pub tool_calls: u32,
    /// Matched authority-check budget.
    pub authority_checks: u32,
    /// Matched context-item budget.
    pub context_items: u32,
    /// Structural validity in parts per million.
    pub structural_validity_ppm: u32,
    /// Cascade correctness in parts per million.
    pub cascade_correctness_ppm: u32,
    /// Poisoning resistance in parts per million.
    pub poisoning_resistance_ppm: u32,
    /// Downstream utility delta in parts per million.
    pub downstream_utility_ppm: i32,
    /// Canonical storage bytes.
    pub storage_bytes: u64,
    /// Retrieval work items.
    pub retrieval_items: u64,
    /// Abstention in parts per million.
    pub abstention_ppm: u32,
}

/// Separate structural and empirical evaluation result.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct EvaluationRow {
    /// Structural validation verdict.
    pub structural_verdict: &'static str,
    /// Empirical correctness-first verdict.
    pub empirical_verdict: &'static str,
    /// Matched arm observations.
    pub arms: Vec<ArmRow>,
}

/// Exact identities and role actors for external review.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ReviewBindings {
    /// Candidate identity.
    pub candidate: String,
    /// Proposer actor.
    pub proposer: String,
    /// Reviewer actor.
    pub reviewer: String,
    /// Verifier actor.
    pub verifier: String,
    /// Judge actor.
    pub judge: String,
    /// Promoter actor.
    pub promoter: String,
    /// Reviewer record.
    pub review: String,
    /// Verifier record.
    pub verification: String,
    /// Immutable parent snapshot.
    pub parent_snapshot: String,
    /// Exact rollback plan.
    pub rollback: String,
    /// External authority decision.
    pub authority_decision: String,
}

/// External promotion observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PromotionRow {
    /// Final state for the evaluated learned candidate.
    pub state: &'static str,
    /// A denied request called the protected port.
    pub denied_port_called: bool,
    /// A separately tested approved plan called the protected port.
    pub approved_port_called: bool,
    /// Whether the approved observation matched the core plan.
    pub approved_observed: bool,
    /// Exact role, review, snapshot, rollback, and authority bindings.
    pub bindings: ReviewBindings,
}

/// Complete bounded learned-memory campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Schema identity.
    pub schema: &'static str,
    /// Replaceable families checked against one adapter contract.
    pub model_families: Vec<&'static str>,
    /// Operation kinds exercised by focused tests and the fixture.
    pub operation_kinds: Vec<&'static str>,
    /// Proposal observations.
    pub proposal: ProposalRow,
    /// Corpus observations.
    pub corpus: CorpusRow,
    /// Evaluation observations.
    pub evaluation: EvaluationRow,
    /// Promotion observations.
    pub promotion: PromotionRow,
    /// Deterministic controls.
    pub controls: Vec<Control>,
    /// Whether every control passed.
    pub is_all_passed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}
