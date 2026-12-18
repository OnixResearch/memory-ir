//! One BLAKE3-bound deployment receipt scoped to the observed cohort.

/// Receipt schema.
pub const RECEIPT_SCHEMA: &str = "neural-stream.memory-operations-receipt.v1";

/// Campaign parts bound by the receipt.
pub(super) struct Parts<'campaign> {
    pub(super) deployment: &'campaign super::DeploymentRow,
    pub(super) positive: &'campaign super::PositiveRow,
    pub(super) incidents: &'campaign [super::IncidentRow],
    pub(super) controls: &'campaign [super::ControlRow],
    pub(super) indicators: &'campaign super::IndicatorRow,
    pub(super) verdict: &'static str,
}

/// Scoped deployment receipt binding every operations identity.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Services, links, trust map, ceilings, and authority epoch.
    pub deployment_blake3: String,
    /// Exact per-service identities and host placements.
    pub services_blake3: String,
    /// Candidate release, predecessor, and observed cohort.
    pub release_blake3: String,
    /// Authority epoch, signature, and external key identities.
    pub authority_blake3: String,
    /// Revocation-observation age at admission.
    pub revocation_blake3: String,
    /// Canary gates, traffic decision, and active route.
    pub rollout_blake3: String,
    /// Exported observability records.
    pub observation_blake3: String,
    /// Incident drills and operator receipts.
    pub incident_blake3: String,
    /// Restore and fencing drill details through the recovery contract.
    pub recovery_blake3: String,
    /// Measured indicators and thresholds.
    pub indicator_blake3: String,
    /// Conformance controls.
    pub controls_blake3: String,
    /// Observed canary cohort this receipt is scoped to.
    pub cohort_blake3: String,
    /// Campaign verdict.
    pub verdict: &'static str,
    /// Always false.
    pub is_availability_claimed: bool,
    /// Always false.
    pub is_slo_claimed: bool,
    /// Always false.
    pub is_key_custody_claimed: bool,
    /// Always false.
    pub is_outside_effect_reversal_claimed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

pub(super) fn recovery_rows(incidents: &[super::IncidentRow]) -> Vec<&super::IncidentRow> {
    incidents
        .iter()
        .filter(|row| row.action == "Restore" || row.action == "FenceWriter")
        .collect()
}

// r[impl memory_operations.receipt]
/// Bind every deployment, service, release, authority, revocation, rollout,
/// observation, incident, recovery, indicator, and result identity.
///
/// # Errors
///
/// Returns [`super::super::Error::Encoding`] when a part cannot be serialized.
pub(super) fn build(parts: &Parts<'_>) -> Result<Receipt, super::super::Error> {
    let positive = parts.positive;
    let deployment = parts.deployment;
    debug_assert!(matches!(parts.verdict, super::VERIFIED | super::INCOMPLETE));
    debug_assert!(!positive.is_key_material_held);
    let mut receipt = Receipt {
        schema: RECEIPT_SCHEMA,
        deployment_blake3: super::super::digest(deployment)?,
        services_blake3: super::super::digest(&deployment.services)?,
        release_blake3: super::super::digest(&(
            &positive.release_blake3,
            &positive.predecessor_blake3,
            &positive.cohort_blake3,
        ))?,
        authority_blake3: super::super::digest(&(
            &deployment.authority_epoch_blake3,
            &positive.signature_blake3,
            &positive.signing_key_blake3,
        ))?,
        revocation_blake3: super::super::digest(&positive.revocation_age_ms)?,
        rollout_blake3: super::super::digest(&(
            &positive.canary_gates,
            positive.throughput_delta_ppm,
            &positive.traffic,
            &positive.active_blake3,
        ))?,
        observation_blake3: super::super::digest(&positive.exports)?,
        incident_blake3: super::super::digest(&parts.incidents)?,
        recovery_blake3: super::super::digest(&recovery_rows(parts.incidents))?,
        indicator_blake3: super::super::digest(parts.indicators)?,
        controls_blake3: super::super::digest(&parts.controls)?,
        cohort_blake3: positive.cohort_blake3.clone(),
        verdict: parts.verdict,
        is_availability_claimed: false,
        is_slo_claimed: false,
        is_key_custody_claimed: false,
        is_outside_effect_reversal_claimed: false,
        non_claims: super::NON_CLAIMS.to_vec(),
        receipt_blake3: String::new(),
    };
    receipt.receipt_blake3 = super::super::digest(&receipt)?;
    debug_assert_eq!(receipt.receipt_blake3.len(), 64);
    Ok(receipt)
}
