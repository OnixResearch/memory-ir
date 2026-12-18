/// One finite conflict-policy case.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct DecisionRow {
    /// Stable case identifier.
    pub id: &'static str,
    /// Resolve, abstain, reopen, or keep-open.
    pub decision: &'static str,
    /// Selected claim identity for a resolution only.
    pub selected_claim_blake3: Option<String>,
    /// Explicit abstention or keep-open reason, when any.
    pub reason: Option<&'static str>,
    /// Whether authoritative use remains excluded.
    pub use_excluded: bool,
    /// Transition artifact identity for a planned repository write.
    pub transition_artifact_blake3: Option<String>,
    /// Authority decision bound by a planned repository write.
    pub authority_decision_blake3: Option<String>,
    /// Whether a repository write was planned.
    pub effect_planned: bool,
    /// Always false for pure-core plans.
    pub effect_observed: bool,
    /// Number of retained incompatible claims.
    pub retained_claims: u16,
    /// Number of retained evidence identities.
    pub retained_evidence: u16,
}

/// Bounded policy export and conflict-transition fixture output.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PolicyCampaign {
    /// Fixture schema.
    pub schema: &'static str,
    /// Exact Nickel Export source revision.
    pub nickel_export_revision: &'static str,
    /// Authored Nickel source identity.
    pub source_identity: String,
    /// Generated JSON identity.
    pub output_identity: String,
    /// Export manifest identity.
    pub manifest_identity: String,
    /// Current validated policy identity.
    pub policy_blake3: String,
    /// Source scope count.
    pub source_scope_count: u16,
    /// Minimum support artifact count.
    pub minimum_evidence_count: u16,
    /// Maximum claim age in seconds.
    pub max_age_seconds: i64,
    /// Frozen incompatible claim identities.
    pub claim_identities: Vec<String>,
    /// Frozen evidence identities used across cases.
    pub evidence_identities: Vec<String>,
    /// Current resolver authority-decision identity.
    pub authority_decision_blake3: String,
    /// Finite decision cases.
    pub cases: Vec<DecisionRow>,
    /// Whether two complete campaign evaluations matched.
    pub replay_identical: bool,
    /// True when authority, confidence, salience, support, and counterexamples remained separate.
    pub dimensions_separate: bool,
    /// True only when all expected case outcomes passed.
    pub all_passed: bool,
    /// Explicit limits on campaign claims.
    pub non_claims: Vec<&'static str>,
}
