/// One deterministic crash or success scenario.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ScenarioRow {
    /// Stable scenario identifier.
    pub id: &'static str,
    /// Terminal receipt status.
    pub status: &'static str,
    /// Ordered observed phases.
    pub observed_phases: Vec<&'static str>,
    /// Active epoch after the scenario.
    pub active_epoch_blake3: String,
    /// Retained artifact count.
    pub artifact_count: u16,
    /// Whether immutable evidence remained present.
    pub evidence_retained: bool,
    /// BLAKE3-bound receipt identity.
    pub receipt_blake3: String,
}

/// One pure recovery decision in the finite crash matrix.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RecoveryRow {
    /// Observed durable phase.
    pub phase: &'static str,
    /// Next action selected by the core.
    pub decision: &'static str,
}

/// Bounded repository transition and recovery campaign output.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CampaignOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Exact Kamacite source revision.
    pub kamacite_revision: &'static str,
    /// Exact Animus source revision.
    pub animus_revision: &'static str,
    /// Exact repository semantic-operation identities.
    pub operation_identities: crate::commit::seal::OperationIdentities,
    /// Transaction and crash scenarios.
    pub scenarios: Vec<ScenarioRow>,
    /// Pure recovery decision matrix.
    pub recovery: Vec<RecoveryRow>,
    /// True only when every scenario and recovery row equals its fixed
    /// expected row, evidence stays retained, and the six scenario receipts
    /// are distinct.
    pub all_passed: bool,
    /// Explicit limits on the campaign claims.
    pub non_claims: Vec<&'static str>,
}
