/// One bounded evidence-input campaign result.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CaseRow {
    /// Stable scenario identity.
    pub id: &'static str,
    /// Observed or rejected outcome label.
    pub outcome: String,
    /// Whether active repository publication was observed.
    pub persisted: bool,
    /// Number of atomic repository adapter calls.
    pub atomic_calls: u32,
    /// Number of quarantine adapter calls.
    pub quarantine_calls: u32,
    /// Number of redaction adapter calls.
    pub redaction_calls: u32,
    /// Whether raw restricted input became retrieval-visible.
    pub raw_retrieval_exposed: bool,
    /// Admission receipt identity, when a new receipt was observed.
    pub receipt_blake3: Option<String>,
    /// Whether the scenario matched its exact expected result.
    pub passed: bool,
}

/// Deterministic aggregate from the admission campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Terminal campaign verdict.
    pub verdict: &'static str,
    /// Exact inbound adapter identity.
    pub inbound_adapter: &'static str,
    /// Pinned Valence redaction-evidence cohort.
    pub valence_revision: &'static str,
    /// Number of scenarios.
    pub case_count: u32,
    /// Whether every scenario passed.
    pub all_passed: bool,
    /// Ordered scenario rows.
    pub cases: Vec<CaseRow>,
    /// Explicit limits on campaign claims.
    pub non_claims: Vec<&'static str>,
}
