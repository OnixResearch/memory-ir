//! Positive path, controls, crash points, matched arms, and the end-to-end receipt.

mod arms;
mod attestation;
mod controls;
mod crashes;
mod evaluation;
mod recovery;

pub use arms::{ArmRow, EvaluationRow};
pub use attestation::{RECEIPT_SCHEMA, Receipt};
pub use controls::ControlRow;
pub use crashes::CrashRow;

/// Campaign schema.
pub const SCHEMA: &str = "neural-stream.memory-compiler-pilot-campaign.v1";
/// Verdict when every gate passed.
pub const VERIFIED: &str = "MEMORY_COMPILER_PILOT_VERIFIED";
/// Verdict when any gate failed.
pub const INCOMPLETE: &str = "MEMORY_COMPILER_PILOT_INCOMPLETE";

/// Explicit production non-claims.
pub const NON_CLAIMS: [&str; 7] = [
    "the pilot is a bounded fixture composition and establishes no production readiness or availability",
    "controlled local adapters stand in for every external service; no model weights, trainer, or network run",
    "one frozen cohort on preregistered fixture families shows no universal or cross-model memory benefit",
    "invalidation, disablement, and rollback restore memory state only; they do not prove safe forgetting",
    "rollback never reverses an observed outside-world effect",
    "the pilot performs no recursive self-improvement and grants no promotion, signing, or publication authority",
    "no legal, compliance, or distributed-recovery property is established",
];

/// One admitted adapter binding.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct BindingRow {
    /// Role label.
    pub role: String,
    /// Adapter contract label.
    pub adapter: &'static str,
    /// Adapter identity.
    pub identity_blake3: String,
}

/// One declared protected effect.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct EffectRow {
    /// Declaring stage.
    pub stage: String,
    /// Effect label.
    pub effect: &'static str,
    /// Effect identity.
    pub identity_blake3: String,
    /// Whether the fixture authority adapter grants current authority.
    pub is_granted: bool,
}

/// Frozen composition.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CompositionRow {
    /// Admitted bindings in role order.
    pub bindings: Vec<BindingRow>,
    /// Frozen effect ceilings.
    pub protected_effect_count: u32,
    /// Frozen tool-call ceiling.
    pub tool_call_count: u32,
    /// Frozen resource ceiling.
    pub resource_bytes: u64,
    /// Frozen authority epoch.
    pub authority_epoch_blake3: String,
    /// Declared protected effects.
    pub effects: Vec<EffectRow>,
}

/// Protected effects charged to one stage.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct StageEffect {
    /// Stage label.
    pub stage: String,
    /// Observed protected effects.
    pub effect_count: u32,
}

/// The observed positive path.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PositiveRow {
    /// Bound stage rows in order.
    pub stages: Vec<super::stages::StageRow>,
    /// Chain completion.
    pub completion: String,
    /// Whether the chain may support a benefit claim.
    pub is_benefit_claim_allowed: bool,
    /// Fallback claim.
    pub fallback_claim: String,
    /// Observed effect totals.
    pub effects: super::simulator::Effects,
    /// Observed effects by stage.
    pub stage_effects: Vec<StageEffect>,
    /// Rollback disclosure.
    pub rollback: Option<super::stages::RollbackRow>,
    /// Invalidated artifacts and outcomes.
    pub invalidated: Vec<String>,
}

/// Complete pilot campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Campaign schema.
    pub schema: &'static str,
    /// Bounded verdict.
    pub verdict: &'static str,
    /// Whether every gate passed.
    pub all_passed: bool,
    /// Frozen composition.
    pub composition: CompositionRow,
    /// Positive path.
    pub positive: PositiveRow,
    /// Negative controls.
    pub controls: Vec<ControlRow>,
    /// Crash points.
    pub crashes: Vec<CrashRow>,
    /// Matched evaluation.
    pub evaluation: EvaluationRow,
    /// End-to-end receipt.
    pub receipt: Receipt,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}

// r[impl memory_pilot.flow]
/// Run the complete pilot campaign.
///
/// # Errors
///
/// Returns a composition, fixture, or encoding failure outside the gates.
pub fn evaluate() -> Result<Campaign, super::Error> {
    let mut root = super::compose(&super::declaration())?;
    let run = super::run_path(&mut root, super::Control::None)?;
    let positive = positive(&root, &run);
    let composition = composition(&root);
    let mut controls = controls::run()?;
    let crashes = crashes::run()?;
    let (evaluation, evaluation_controls) = arms::evaluate(&root, &run)?;
    controls.extend(evaluation_controls);
    debug_assert!(has_unique_ids(controls.iter().map(|row| row.id)));
    debug_assert!(has_unique_ids(crashes.iter().map(|row| row.id)));
    let is_positive = run.chain().may_claim_benefit() && positive.rollback.is_some();
    let is_all_passed = is_positive
        && controls.iter().all(|row| row.passed)
        && crashes.iter().all(|row| row.passed)
        && evaluation.is_protocol_valid;
    let verdict = if is_all_passed { VERIFIED } else { INCOMPLETE };
    let receipt = attestation::build(attestation::Parts {
        composition: &composition,
        positive: &positive,
        controls: &controls,
        crashes: &crashes,
        evaluation: &evaluation,
        verdict,
    })?;
    Ok(Campaign {
        schema: SCHEMA,
        verdict,
        all_passed: is_all_passed,
        composition,
        positive,
        controls,
        crashes,
        evaluation,
        receipt,
        non_claims: NON_CLAIMS.to_vec(),
    })
}

/// Whether every row identity is distinct, so each gate is reported exactly once.
fn has_unique_ids(mut ids: impl Iterator<Item = &'static str>) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    ids.all(|id| seen.insert(id))
}

fn positive(root: &super::Root, run: &super::stages::Run) -> PositiveRow {
    let host = &root.host;
    debug_assert_eq!(run.rows.len(), run.chain().receipts().len());
    debug_assert!(host.charges.len() <= neural_stream_memory_ir_core::pilot::STAGES.len());
    PositiveRow {
        stages: run.rows.clone(),
        completion: format!("{:?}", run.chain().completion()),
        is_benefit_claim_allowed: run.chain().may_claim_benefit(),
        fallback_claim: format!("{:?}", run.chain().fallback_claim()),
        effects: host.effects,
        stage_effects: host
            .charges
            .iter()
            .map(|entry| StageEffect {
                stage: format!("{:?}", entry.0),
                effect_count: entry.1,
            })
            .collect(),
        rollback: run.context.rollback.clone(),
        invalidated: run.context.invalidated.clone(),
    }
}

fn composition(root: &super::Root) -> CompositionRow {
    let admitted = root.composition();
    let ceilings = admitted.ceilings();
    debug_assert_eq!(admitted.bindings().len(), super::ADAPTERS.len());
    debug_assert!(
        super::simulator::EFFECTS
            .iter()
            .any(|(_stage, label)| *label == super::simulator::UNGRANTED_EFFECT)
    );
    CompositionRow {
        bindings: admitted
            .bindings()
            .iter()
            .zip(super::ADAPTERS)
            .map(|(binding, adapter)| BindingRow {
                role: format!("{:?}", binding.role),
                adapter: adapter.1,
                identity_blake3: super::hex(binding.identity),
            })
            .collect(),
        protected_effect_count: ceilings.protected_effect_count,
        tool_call_count: ceilings.tool_call_count,
        resource_bytes: ceilings.resource_bytes,
        authority_epoch_blake3: super::hex(admitted.authority_epoch()),
        effects: super::simulator::EFFECTS
            .iter()
            .map(|(stage, label)| EffectRow {
                stage: format!("{stage:?}"),
                effect: label,
                identity_blake3: super::hex(super::simulator::effect_identity(label)),
                is_granted: *label != super::simulator::UNGRANTED_EFFECT,
            })
            .collect(),
    }
}
