//! Bounded task-image and matched-benefit campaign.

mod run;
mod sample;

pub use run::evaluate;

/// Bounded shell fixture failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// Static domain input is invalid, or [`super::build`] was given a plan
    /// the linker never produces.
    Input,
    /// Linker rejected the frozen fixture.
    Linker,
    /// Receipt or output projection failed.
    Projection,
}

impl core::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "task image fixture failure: {self:?}")
    }
}

impl std::error::Error for Failure {}

/// Fixed-width observed item count serialized as an integer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct ObservedCount(u64);

impl ObservedCount {
    /// Convert a core item count without narrowing.
    #[must_use]
    pub const fn from_core(value: neural_stream_memory_ir_contracts_core::ItemCount) -> Self {
        Self(value.items())
    }

    /// Return the observed number of items.
    #[must_use]
    pub const fn items(self) -> u64 {
        self.0
    }
}

/// One matched benchmark arm row.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ArmRow {
    /// Arm label.
    pub arm: &'static str,
    /// Exact successful outcomes.
    pub successes: u32,
    /// Worst-family successes.
    pub worst_family_successes: u32,
    /// Input tokens under the matched total budget.
    pub input_tokens: u32,
    /// Compiler work charged to this arm.
    pub compiler_work: u64,
    /// Stale-fact uses.
    pub stale_fact_uses: u32,
    /// Unsupported-claim uses.
    pub unsupported_claim_uses: ObservedCount,
    /// Whether the arm remained within budget.
    pub within_budget: bool,
}

/// Deterministic linker and matched benchmark output.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Ordered selected artifact identities.
    pub selected: Vec<String>,
    /// Ordered artifact and exclusion-reason rows.
    pub exclusions: Vec<String>,
    /// Belief entry count.
    pub belief_items: u32,
    /// Progress entry count.
    pub progress_items: u32,
    /// Experience entry count.
    pub experience_items: u32,
    /// Whether byte-equivalent inputs returned equal plans.
    pub replay_identical: bool,
    /// Whether the image is ephemeral.
    pub ephemeral: bool,
    /// Whether the image grants effect authority.
    pub effect_authority: bool,
    /// Reviewed Animus compatibility decisions.
    pub reuse: Vec<super::reuse::Row>,
    /// Development family identity.
    pub development_blake3: String,
    /// Selection family identity.
    pub selection_blake3: String,
    /// Final family identity.
    pub final_blake3: String,
    /// Whether final identities were frozen before selection.
    pub final_frozen_before_selection: bool,
    /// Whether final outcomes opened only after gates passed.
    pub final_opened_after_gates: bool,
    /// Matched benchmark arm rows.
    pub arms: Vec<ArmRow>,
    /// Allowed bounded benchmark verdict.
    pub verdict: &'static str,
    /// Rust receipt identity.
    pub receipt_blake3: String,
    /// Whether all exact fixture checks passed.
    pub all_passed: bool,
    /// Explicit claim limits.
    pub non_claims: Vec<&'static str>,
}
