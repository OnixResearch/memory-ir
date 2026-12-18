//! Positive deployment path, incident drills, conformance controls, measured
//! indicators, and the scoped deployment receipt.

mod attestation;
mod drilling;
mod faults;
mod gating;
mod measured;
mod positive;
mod sample;

pub use attestation::{RECEIPT_SCHEMA, Receipt};
pub use measured::{IndicatorRow, SampleRow, ThresholdRow};
pub use positive::{ExportRow, PositiveRow};

/// Campaign schema.
pub const SCHEMA: &str = "neural-stream.memory-operations-campaign.v1";
/// Verdict when every gate passed.
pub const VERIFIED: &str = "MEMORY_OPERATIONS_VERIFIED";
/// Verdict when any gate failed.
pub const INCOMPLETE: &str = "MEMORY_OPERATIONS_INCOMPLETE";

/// Explicit operations non-claims.
pub const NON_CLAIMS: [&str; 7] = [
    "the campaign exercises one frozen fixture deployment and one observed canary cohort only",
    "controlled fake adapters stand in for every host, credential store, custodian, feed, and collector; no real host, credential, or key was used",
    "no availability, latency, or service-level objective is guaranteed; indicators are measured over controlled fixture clocks and drill observations",
    "no key-custody property of any real custodian is established; signing keys stayed with a fake external custodian",
    "rollback restores route state only and never reverses an observed outside-world effect",
    "deployment success, process health, and metrics grant no domain, signing, promotion, or effect authority",
    "no cloud vendor, orchestrator, or OnixOS deployment type was selected or exercised",
];

/// One service binding.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ServiceRow {
    /// Service label.
    pub service: String,
    /// Reviewed host placement.
    pub host_blake3: String,
    /// Exact identities in component order: binary, configuration, policy,
    /// schema, protocol, repository, model, adapter.
    pub identities_blake3: Vec<String>,
}

/// The admitted deployment.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct DeploymentRow {
    /// Admitted services in canonical order.
    pub services: Vec<ServiceRow>,
    /// Admitted network paths as `source->target`.
    pub links: Vec<String>,
    /// Trust map as `service:effect`.
    pub trust: Vec<String>,
    /// Frozen protected-effect ceiling.
    pub protected_effect_count: u32,
    /// Frozen signing-request ceiling.
    pub signing_request_count: u32,
    /// Frozen export-byte ceiling.
    pub export_bytes: u64,
    /// Admitted authority epoch.
    pub authority_epoch_blake3: String,
}

/// One incident drill.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct IncidentRow {
    /// Action label.
    pub action: String,
    /// Settled standing label.
    pub standing: String,
    /// Operator receipt identity.
    pub receipt_blake3: String,
    /// Observed detail.
    pub detail: String,
}

/// One conformance control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ControlRow {
    /// Stable control identity.
    pub id: &'static str,
    /// Required core control this row covers, when it covers one.
    pub control: Option<String>,
    /// Spec requirement label.
    pub requirement: &'static str,
    /// Expected observation.
    pub expected: &'static str,
    /// Actual observation.
    pub observed: String,
    /// Whether the observation matched and every side condition held.
    pub passed: bool,
}

/// Deployment-gate coverage of the required control roster.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CoverageRow {
    /// Required controls in canonical order.
    pub required: Vec<String>,
    /// First required control without a passing row.
    pub missing: Option<String>,
}

/// Complete operations campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Campaign schema.
    pub schema: &'static str,
    /// Bounded verdict.
    pub verdict: &'static str,
    /// Whether every gate passed.
    pub all_passed: bool,
    /// Admitted deployment.
    pub deployment: DeploymentRow,
    /// Positive path.
    pub positive: PositiveRow,
    /// Positive incident drills.
    pub incidents: Vec<IncidentRow>,
    /// Conformance controls.
    pub controls: Vec<ControlRow>,
    /// Deployment-gate coverage.
    pub coverage: CoverageRow,
    /// Measured indicators.
    pub indicators: IndicatorRow,
    /// Scoped deployment receipt.
    pub receipt: Receipt,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}

/// One control observation before it becomes a row.
pub(super) struct Check {
    pub(super) id: &'static str,
    pub(super) control: Option<neural_stream_memory_ir_core::operations::Control>,
    pub(super) requirement: &'static str,
    pub(super) expected: &'static str,
    pub(super) observed: String,
    pub(super) is_holding: bool,
}

/// Turn one check into a row: passed only when the label matches and every
/// side condition held.
pub(super) fn row(check: Check) -> ControlRow {
    let is_matching = check.observed == check.expected;
    ControlRow {
        id: check.id,
        control: check.control.map(|control| super::label(&control)),
        requirement: check.requirement,
        expected: check.expected,
        observed: check.observed,
        passed: is_matching && check.is_holding,
    }
}

// r[impl memory_operations.tests]
/// Run the complete operations campaign.
///
/// # Errors
///
/// Returns a composition, port, fixture, or encoding failure outside the gates.
pub fn evaluate() -> Result<Campaign, super::Error> {
    let observed = positive::run()?;
    let mut controls = gating::run()?;
    controls.extend(faults::run()?);
    let ids: Vec<&str> = controls.iter().map(|control| control.id).collect();
    let unique_ids: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
    debug_assert_eq!(unique_ids.len(), ids.len());
    let coverage = coverage(&controls);
    let indicators = measured::assess(&observed.inputs)?;
    let deployment = positive::deployment(&observed.deployment);
    let is_all_passed = observed.positive.is_complete
        && observed
            .incidents
            .iter()
            .all(|row| row.standing == "Executed")
        && controls.iter().all(|row| row.passed)
        && coverage.missing.is_none()
        && indicators.breaches.is_empty();
    let verdict = if is_all_passed { VERIFIED } else { INCOMPLETE };
    let receipt = attestation::build(&attestation::Parts {
        deployment: &deployment,
        positive: &observed.positive,
        incidents: &observed.incidents,
        controls: &controls,
        indicators: &indicators,
        verdict,
    })?;
    debug_assert_eq!(receipt.verdict, verdict);
    Ok(Campaign {
        schema: SCHEMA,
        verdict,
        all_passed: is_all_passed,
        deployment,
        positive: observed.positive,
        incidents: observed.incidents,
        controls,
        coverage,
        indicators,
        receipt,
        non_claims: NON_CLAIMS.to_vec(),
    })
}

/// Map passing rows onto the required roster and run the core coverage gate.
fn coverage(controls: &[ControlRow]) -> CoverageRow {
    let required = neural_stream_memory_ir_core::operations::CONTROLS;
    let mut passed = Vec::with_capacity(required.len());
    for control in required {
        let label = super::label(&control);
        let is_passed = controls
            .iter()
            .any(|row| row.passed && row.control.as_deref() == Some(label.as_str()));
        if is_passed {
            passed.push(control);
        }
    }
    CoverageRow {
        required: required.iter().map(super::label).collect(),
        missing: neural_stream_memory_ir_core::operations::require_controls(&passed)
            .err()
            .map(|control| super::label(&control)),
    }
}

/// Show the coverage gate stays incomplete without the secret-log fixture.
fn coverage_check() -> Check {
    let without_secret_log: Vec<_> = neural_stream_memory_ir_core::operations::CONTROLS
        .into_iter()
        .filter(|control| *control != neural_stream_memory_ir_core::operations::Control::SecretLog)
        .collect();
    let missing = neural_stream_memory_ir_core::operations::require_controls(&without_secret_log);
    Check {
        id: "secret-log-fixture-absent",
        control: None,
        requirement: "memory_operations.tests",
        expected: "SecretLog",
        observed: missing
            .err()
            .map_or_else(String::new, |control| super::label(&control)),
        is_holding: without_secret_log.len() == 10,
    }
}
