//! Bounded deterministic retention campaign.

/// One bounded retention scenario result.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CaseRow {
    /// Stable scenario identity.
    pub id: &'static str,
    /// Observed `decision:status` pair.
    pub outcome: String,
    /// Denial label the receipt records, when the core refused the request.
    pub denial: Option<&'static str>,
    /// Number of routing fence adapter calls.
    pub fence_calls: u32,
    /// Number of disable adapter calls.
    pub disable_calls: u32,
    /// Number of location removal adapter calls.
    pub removal_calls: u32,
    /// Whether deletion was reported complete.
    pub deletion_complete: bool,
    /// Whether repository payload deletion was observed.
    pub payload_deleted: bool,
    /// Subjects with no observed successful outcome.
    pub unobserved: Vec<String>,
    /// Items left unresolved without a successful claim.
    pub unresolved: Vec<String>,
    /// Whether any unlearning claim was made.
    pub unlearning_claimed: bool,
    /// Retention receipt identity, when one was recorded or replayed.
    pub receipt_blake3: Option<String>,
    /// Whether the scenario matched its exact expected result.
    pub passed: bool,
}

/// Deterministic aggregate from the retention campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Terminal campaign verdict.
    pub verdict: &'static str,
    /// Number of scenarios.
    pub case_count: u32,
    /// Whether every scenario passed.
    pub all_passed: bool,
    /// Ordered scenario rows.
    pub cases: Vec<CaseRow>,
    /// Explicit limits on campaign claims.
    pub non_claims: Vec<&'static str>,
}
