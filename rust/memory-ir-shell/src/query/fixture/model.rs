/// One bounded query campaign result.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CaseRow {
    /// Stable scenario identity.
    pub id: &'static str,
    /// Selected source or rejection label.
    pub outcome: String,
    /// Authoritative scan call count.
    pub base_calls: u32,
    /// Index or cache call count.
    pub accelerator_calls: u32,
    /// Number of returned records.
    pub result_items: u32,
    /// Whether the result was truncated.
    pub truncated: bool,
    /// Whether the result was complete within declared bounds.
    pub complete: bool,
    /// Query receipt identity, when observed.
    pub receipt_blake3: Option<String>,
    /// Whether the exact expected outcome occurred.
    pub passed: bool,
}

/// Deterministic query, index, cache, and recall campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Terminal campaign verdict.
    pub verdict: &'static str,
    /// Stable ordering contract identity.
    pub ordering_blake3: String,
    /// Number of cases.
    pub case_count: u32,
    /// Whether all cases passed.
    pub all_passed: bool,
    /// Ordered case rows.
    pub cases: Vec<CaseRow>,
    /// Explicit claim limits.
    pub non_claims: Vec<&'static str>,
}
