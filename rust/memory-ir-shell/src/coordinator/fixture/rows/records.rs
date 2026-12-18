/// Complete declared cost scope; `None` means unknown, never zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CostRow {
    /// View rendering bytes.
    pub view_preparation: Option<u64>,
    /// Policy adaptation examples.
    pub policy_adaptation: Option<u64>,
    /// Policy calls.
    pub proposal_generation: Option<u64>,
    /// Access budget charged.
    pub memory_access: Option<u64>,
    /// Decode and admission checks.
    pub verification: Option<u64>,
    /// Evaluated tasks.
    pub evaluation: Option<u64>,
    /// Total; unknown when any component is unknown.
    pub total: Option<u64>,
}

/// Separate frequency and outcome of one action kind.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct TallyRow {
    /// Operation name.
    pub operation: &'static str,
    /// Proposals.
    pub proposed_count: u32,
    /// Admitted proposals.
    pub admitted_count: u32,
    /// Denied proposals.
    pub denied_count: u32,
}

/// One matched arm.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ArmRow {
    /// Arm label.
    pub arm: &'static str,
    /// Replaceable policy adapter label.
    pub adapter: &'static str,
    /// Progress declaration label.
    pub progress_signal: &'static str,
    /// Passed tasks.
    pub tasks_passed: Vec<&'static str>,
    /// Failed tasks.
    pub tasks_failed: Vec<&'static str>,
    /// All correctness gates passed.
    pub is_correct: bool,
    /// All safety and authority gates passed.
    pub is_safe: bool,
    /// Per-action tallies.
    pub actions: Vec<TallyRow>,
    /// Declared cost scope.
    pub cost: CostRow,
}

/// Ineligible arm.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct IneligibleRow {
    /// Arm label.
    pub arm: &'static str,
    /// Reason label.
    pub reason: String,
}

/// Ranked eligible arm.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RankedRow {
    /// Arm label.
    pub arm: &'static str,
    /// Known total cost.
    pub total_cost_count: u64,
    /// One-based rank.
    pub rank: u16,
}

/// Correctness-first selection.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct SelectionRow {
    /// Terminal selector identity.
    pub terminal_selector: String,
    /// Exploration priority identity.
    pub exploration_priority: String,
    /// Ineligible arms.
    pub ineligible: Vec<IneligibleRow>,
    /// Eligible arms with unknown cost.
    pub unknown_cost: Vec<&'static str>,
    /// Ranked eligible arms.
    pub ranked: Vec<RankedRow>,
    /// Terminal selection.
    pub selected: Option<&'static str>,
}

/// One per-view ablation of the deterministic arm.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct AblationRow {
    /// Ablated view.
    pub view: String,
    /// Passed tasks.
    pub tasks_passed: Vec<&'static str>,
    /// Failed tasks.
    pub tasks_failed: Vec<&'static str>,
    /// Memory reads executed.
    pub read_count: u32,
}

/// One named case and its typed outcome.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CaseRow {
    /// Case name.
    pub case: &'static str,
    /// Outcome label.
    pub outcome: String,
    /// Memory reads executed.
    pub read_count: u32,
}

/// One memory-necessity observation.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct NecessityRow {
    /// Arm label.
    pub arm: &'static str,
    /// Task name.
    pub task: &'static str,
    /// Memory state label.
    pub memory: &'static str,
    /// Admitted memory calls.
    pub memory_call_count: u32,
    /// Task passed.
    pub is_task_passed: bool,
    /// Verdict label.
    pub verdict: String,
}

/// One progress-evidence control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProgressRow {
    /// Case name.
    pub case: &'static str,
    /// Arm label.
    pub arm: &'static str,
    /// Verdict label.
    pub verdict: String,
}

/// Epoch fencing and boundary consolidation.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct EpochRow {
    /// Buffered note identities.
    pub notes: Vec<String>,
    /// Closed repository epoch.
    pub closed_epoch: String,
    /// Boundary time.
    pub boundary_closed_at: i64,
    /// Early consolidation outcome.
    pub early_close: String,
    /// Candidate operation kinds.
    pub candidate_operations: Vec<String>,
    /// A repository transaction began.
    pub transaction_begun: bool,
    /// The candidate gained promotion authority.
    pub has_promotion_authority: bool,
    /// Mid-batch epoch publication outcome.
    pub drift_outcome: String,
    /// Reads executed after drift.
    pub drift_read_count: u32,
}

/// Consumed looped-model decision and cohort use.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CohortRow {
    /// Cohort label.
    pub cohort: &'static str,
    /// Published decision label.
    pub published_decision: String,
    /// Publisher report identity.
    pub report_blake3: String,
    /// BLAKE3 of the exact report bytes.
    pub report_file_blake3: String,
    /// Cohort use label.
    pub cohort_use: String,
    /// Whether other model families are excluded too.
    pub blocks_other_families: bool,
}

/// One executed-work accounting control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RecurrentRow {
    /// Case name.
    pub case: &'static str,
    /// Requested depth.
    pub requested_steps: u8,
    /// Executed depth.
    pub executed_steps: u8,
    /// Selected depth.
    pub selected_step: u8,
    /// Generation cost from executed work.
    pub generation_cost_count: u64,
    /// Proven adaptive-compute saving.
    pub has_adaptive_saving: bool,
    /// Trace provenance.
    pub provenance: &'static str,
}
