//! Frozen campaign observation rows and their JSON report schema.
//!
//! Every row here records what the bounded shell observed. None of them
//! authenticates execution, promotes a candidate, or contacts a service.

/// Deterministic campaign control, separate from measured rows.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Control {
    /// Stable control name.
    pub name: &'static str,
    /// Whether the control passed.
    pub is_passed: bool,
}

/// Observed dataset and cohort binding.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct DatasetRow {
    /// Content identity of the complete observed corpus bytes.
    pub identity: String,
    /// Observed corpus byte count.
    pub bytes: u64,
    /// Admitted training row count.
    pub training_rows: u64,
    /// Frozen training families.
    pub training_families: Vec<u8>,
    /// Frozen family identities for each held-out partition, in order.
    pub partition_families: Vec<Vec<u8>>,
    /// Every held-out family identity observed in the pilot output.
    pub held_out_families: Vec<u8>,
}

/// One observed complete product.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProductRow {
    /// Product role.
    pub role: &'static str,
    /// Observed byte count.
    pub bytes: u64,
    /// Observed content identity.
    pub identity: String,
}

/// Admitted numerical facts of the frozen training run.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TrainingRow {
    /// Successful optimizer updates.
    pub steps: u64,
    /// Rows per full batch.
    pub samples: u64,
    /// Fixed learning rate.
    pub rate: f64,
    /// Loss before the first update.
    pub initial_loss: f64,
    /// Loss before the last update; not a final-model measurement.
    pub last_pre_update_loss: f64,
    /// Maximum observed numeric-referee error.
    pub maximum_gradient_error: f64,
    /// Parameters decoded from the admitted tensor payload.
    pub parameters: crate::materialization::ports::TensorParameters,
}

/// One measured arm over one partition.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ArmRow {
    /// Partition label.
    pub partition: &'static str,
    /// Arm label.
    pub arm: &'static str,
    /// Observed matched cases.
    pub cases: u32,
    /// Observed threshold-correct cases.
    pub correct: u32,
    /// Worst-family threshold-correct cases.
    pub worst_family_correct: u32,
    /// Exact summed rounded Brier error in millionths.
    pub brier_sum_millionths: u32,
    /// Worst-family summed rounded Brier error in millionths.
    pub worst_family_brier_millionths: u32,
}

/// Matched comparison of the adapter against explicit memory.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct BenefitRow {
    /// Partition label.
    pub partition: &'static str,
    /// No aggregate or per-family correctness regression against explicit memory.
    pub correct_non_regression: bool,
    /// No aggregate or per-family calibration regression against explicit memory.
    pub brier_non_regression: bool,
    /// Strict aggregate correctness gain with no family regression.
    pub aggregate_correct_gain: bool,
    /// Strict aggregate calibration gain with no family regression.
    pub aggregate_brier_gain: bool,
}

/// Immutable-base observation for one partition.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct BaseRow {
    /// Partition label.
    pub partition: &'static str,
    /// Observed base cases.
    pub cases: u32,
    /// Observed base threshold-correct cases.
    pub correct: u32,
    /// Observed base summed rounded Brier error in millionths.
    pub brier_sum_millionths: u32,
    /// Whether the base still returns its frozen answers exactly.
    pub is_stable: bool,
}

/// Family-separation and unrelated-scope observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct InterferenceRow {
    /// Frozen training families.
    pub training_families: Vec<u8>,
    /// Every held-out family identity.
    pub held_out_families: Vec<u8>,
    /// Whether training and held-out families are disjoint.
    pub is_disjoint: bool,
    /// Whether an unrelated task scope is denied before inference.
    pub unrelated_scope_denied: bool,
    /// Whether the base answers were unchanged by adapter training.
    pub base_answers_unchanged: bool,
}

/// Bounded synthetic membership and exact-override observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PrivacyRow {
    /// Number of held-out membership probes attempted.
    pub membership_probes: u32,
    /// Number of probes answered by an unretained scalar; must be zero.
    pub unretained_answers: u32,
    /// Whether an exact-fact override denied adapter inference.
    pub exact_override_denied_adapter: bool,
    /// Whether that override selected the explicitly admitted fallback.
    pub exact_override_selected_fallback: bool,
}

/// Observed cost of the frozen pilot, excluding non-reproducible measures.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CostRow {
    /// Observed optimizer steps.
    pub optimizer_steps: u64,
    /// Observed training rows per full batch.
    pub samples_per_step: u64,
    /// Observed tensor payload bytes.
    pub tensor_bytes: u64,
    /// Observed transcript payload bytes.
    pub transcript_bytes: u64,
    /// Explicit-memory comparisons, one per retained row per evaluated row.
    pub explicit_lookup_comparisons: u64,
    /// Evaluator port calls.
    pub arm_evaluations: u64,
    /// Whether wall time is included in this frozen receipt.
    pub wall_time_included: bool,
}

/// Replay observation for the frozen pilot.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ReplayRow {
    /// Whether a second evaluation produced identical rows.
    pub is_repeatable: bool,
    /// Partitions replayed.
    pub partitions_replayed: u32,
}

/// Observed fence, disable, and fallback sequence.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct FallbackRow {
    /// Accepted ordered steps.
    pub steps: Vec<&'static str>,
    /// Fresh authority observations obtained, one per step.
    pub authority_checks: u32,
    /// In-flight adapter requests observed after disablement.
    pub in_flight_after_disable: u64,
    /// Whether the exact fallback ran without the disabled adapter.
    pub is_complete: bool,
    /// Whether completed-state replay made no additional port call.
    pub replay_made_no_port_calls: bool,
    /// Whether the adapter still denied inference after disablement.
    pub adapter_denied_after_disable: bool,
    /// Whether a promotion attempt was refused before any protected effect.
    pub promotion_attempt_denied: bool,
    /// Lifecycle label retained by the receipt.
    pub promotion_state: &'static str,
}

/// Complete bounded parametric-memory materialization campaign.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Schema identity.
    pub schema: &'static str,
    /// Separate reported dimensions, in frozen order.
    pub dimensions: Vec<&'static str>,
    /// Observed dataset binding.
    pub dataset: DatasetRow,
    /// Observed complete products.
    pub products: Vec<ProductRow>,
    /// Admitted numerical facts.
    pub training: TrainingRow,
    /// Every measured arm row.
    pub arms: Vec<ArmRow>,
    /// Matched benefit comparisons.
    pub benefit: Vec<BenefitRow>,
    /// Base-regression observations.
    pub base_regression: Vec<BaseRow>,
    /// Interference observations.
    pub interference: InterferenceRow,
    /// Privacy observations.
    pub privacy: PrivacyRow,
    /// Cost observations.
    pub cost: CostRow,
    /// Replay observations.
    pub replay: ReplayRow,
    /// Fallback observations.
    pub fallback: FallbackRow,
    /// Reviewed cohort bindings.
    pub reuse: Vec<crate::materialization::reuse::Row>,
    /// Bounded comparison verdict.
    pub verdict: &'static str,
    /// Corruption and rejection controls.
    pub corruption: Vec<Control>,
    /// Deterministic controls.
    pub controls: Vec<Control>,
    /// Whether every control and gate passed.
    pub all_passed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}
