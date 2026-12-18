//! Serializable campaign rows.

mod records;

pub use records::{
    AblationRow, ArmRow, CaseRow, CohortRow, CostRow, EpochRow, IneligibleRow, NecessityRow,
    ProgressRow, RankedRow, RecurrentRow, SelectionRow, TallyRow,
};

/// One deterministic campaign control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Control {
    /// Stable control name.
    pub name: &'static str,
    /// Whether the control passed.
    pub is_passed: bool,
}

/// Exact operation identity bound by the typed-skill registry.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct OperationRow {
    /// Operation name.
    pub name: &'static str,
    /// Operation identity.
    pub identity: String,
}

/// Frozen action protocol.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProtocolRow {
    /// Protocol identity.
    pub identity: String,
    /// Operations in protocol order.
    pub operations: Vec<OperationRow>,
}

/// Frozen task.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct TaskRow {
    /// Task name.
    pub name: &'static str,
    /// Task family.
    pub family: &'static str,
    /// Whether success requires valid external memory.
    pub is_memory_required: bool,
}

/// One rendered Belief entry.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct BeliefRow {
    /// Item identity.
    pub identity: String,
    /// Verified or candidate standing.
    pub standing: String,
    /// Confidence in parts per million.
    pub confidence_ppm: u32,
    /// Retained provenance count.
    pub provenance_count: u32,
}

/// One explicit view exclusion.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ExclusionRow {
    /// View label.
    pub view: String,
    /// Exclusion reason label.
    pub reason: String,
}

/// Bounded view projection summary.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ViewRow {
    /// Belief entries.
    pub belief: Vec<BeliefRow>,
    /// Progress entries.
    pub progress_count: u32,
    /// Experience entries.
    pub experience_count: u32,
    /// Exclusions of a budget-limited projection.
    pub bounded_exclusions: Vec<ExclusionRow>,
    /// Rendered bytes at the frozen bound.
    pub rendered_bytes: u64,
    /// Whether rendering at a tiny bound truncated whole lines.
    pub is_small_bound_truncated: bool,
    /// Views claim canonical status.
    pub is_canonical: bool,
    /// Views claim authority.
    pub has_authority: bool,
}

/// Complete deterministic runtime-coordination campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Campaign schema.
    pub schema: &'static str,
    /// Frozen action protocol.
    pub protocol: ProtocolRow,
    /// Frozen tasks.
    pub tasks: Vec<TaskRow>,
    /// View projection summary.
    pub views: ViewRow,
    /// Matched arm results.
    pub arms: Vec<records::ArmRow>,
    /// Correctness-first terminal selection.
    pub selection: records::SelectionRow,
    /// Per-view ablations.
    pub ablations: Vec<records::AblationRow>,
    /// Invalid-action controls.
    pub invalid_actions: Vec<records::CaseRow>,
    /// Memory-necessity controls.
    pub necessity: Vec<records::NecessityRow>,
    /// Progress-evidence controls.
    pub progress: Vec<records::ProgressRow>,
    /// Epoch fencing and consolidation.
    pub epochs: records::EpochRow,
    /// Coordinator routing cases.
    pub materialization: Vec<records::CaseRow>,
    /// Consumed looped-model cohort decision.
    pub cohort: records::CohortRow,
    /// Executed-work accounting controls.
    pub recurrent: Vec<records::RecurrentRow>,
    /// Every control.
    pub controls: Vec<Control>,
    /// Whether every control passed.
    pub is_all_passed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}
