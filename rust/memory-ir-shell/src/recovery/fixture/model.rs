//! Bounded deterministic disaster-recovery drill campaign.

/// One bounded recovery drill result.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CaseRow {
    /// Stable drill identity.
    pub id: &'static str,
    /// Injected fault label.
    pub fault: &'static str,
    /// Observed `status:decision` pair, or an explicit shell failure label.
    pub outcome: String,
    /// Number of adapter calls this drill observed.
    pub adapter_calls: u32,
    /// Observed terminal status label, when a receipt was recorded.
    pub status: Option<&'static str>,
    /// Observed refusal or stop label.
    pub refusal: Option<&'static str>,
    /// Whether the operation claimed a durable copy exists.
    pub durable_copy_claimed: bool,
    /// Whether the operation claimed replica write authority.
    pub write_authority_claimed: bool,
    /// Whether the operation recorded a durable observation.
    pub is_observed: bool,
    /// Whether an existing receipt was replayed without another effect.
    pub is_replayed: bool,
    /// Whether the active pointer was asked to publish.
    pub is_publication_attempted: bool,
    /// Bounded recovery-point transactions, when measured.
    pub recovery_point_transactions: Option<u64>,
    /// Bounded recovery time, absent when no clock window was observed.
    pub recovery_time_seconds: Option<i64>,
    /// Copies with no observed requested outcome.
    pub pending_copies: Vec<String>,
    /// Receipt identity, when a receipt was recorded or replayed.
    pub receipt_blake3: Option<String>,
    /// Whether the drill matched its exact expected result.
    pub passed: bool,
}

/// Deterministic aggregate of the disaster-recovery campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Terminal campaign verdict.
    pub verdict: &'static str,
    /// Number of drills.
    pub case_count: u32,
    /// Whether every drill passed.
    pub all_passed: bool,
    /// Ordered drill rows.
    pub cases: Vec<CaseRow>,
    /// Always false: this campaign carries no effect authority.
    pub has_effect_authority: bool,
    /// Explicit limits on campaign claims.
    pub non_claims: Vec<&'static str>,
}
