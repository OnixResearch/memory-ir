//! One BLAKE3-bound end-to-end receipt with explicit production non-claims.

/// Receipt schema.
pub const RECEIPT_SCHEMA: &str = "neural-stream.memory-compiler-pilot-receipt.v1";

/// Campaign parts bound by the receipt.
pub(super) struct Parts<'a> {
    pub(super) composition: &'a super::CompositionRow,
    pub(super) positive: &'a super::PositiveRow,
    pub(super) controls: &'a [super::ControlRow],
    pub(super) crashes: &'a [super::CrashRow],
    pub(super) evaluation: &'a super::EvaluationRow,
    pub(super) verdict: &'static str,
}

/// End-to-end receipt binding every pilot identity.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Adapter bindings, ceilings, and authority epoch.
    pub composition_blake3: String,
    /// Declared effects and their grants.
    pub effect_policy_blake3: String,
    /// Stage policy identities in chain order.
    pub stage_policies_blake3: String,
    /// Stage authority decision identities in chain order.
    pub stage_authorities_blake3: String,
    /// Every bound stage row.
    pub stages_blake3: String,
    /// Observed protected effects.
    pub effects_blake3: String,
    /// Negative controls.
    pub controls_blake3: String,
    /// Crash and recovery rows.
    pub recovery_blake3: String,
    /// Rollback disclosure.
    pub rollback_blake3: String,
    /// Preregistered families and budgets.
    pub fixture_blake3: String,
    /// Arm costs and outcomes.
    pub costs_blake3: String,
    /// Evaluation verdict.
    pub evaluation_verdict: String,
    /// Campaign verdict.
    pub verdict: &'static str,
    /// Always false.
    pub is_production_ready: bool,
    /// Always false.
    pub is_universal_benefit_claimed: bool,
    /// Always false.
    pub is_safe_forgetting_claimed: bool,
    /// Always false.
    pub is_unbounded_improvement_claimed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

fn digest(value: &impl serde::Serialize) -> Result<String, super::super::Error> {
    super::super::observed(value).map(super::super::hex)
}

// r[impl memory_pilot.receipts]
/// Bind every component, policy, authority, fixture, stage, effect, cost,
/// recovery, rollback, and verdict identity.
///
/// # Errors
///
/// Returns [`super::super::Error::Encoding`] when a part cannot be serialized.
pub(super) fn build(parts: Parts<'_>) -> Result<Receipt, super::super::Error> {
    debug_assert!(matches!(parts.verdict, super::VERIFIED | super::INCOMPLETE));
    let stages = &parts.positive.stages;
    let policies = stages
        .iter()
        .map(|row| row.policy_blake3.as_str())
        .collect::<Vec<_>>();
    let authorities = stages
        .iter()
        .map(|row| row.authority_blake3.as_str())
        .collect::<Vec<_>>();
    let evaluation = parts.evaluation;
    let fixture = (
        &evaluation.development_blake3,
        &evaluation.selection_blake3,
        &evaluation.final_blake3,
        &evaluation.final_tasks,
        evaluation.tool_call_budget,
        evaluation.input_token_budget,
        evaluation.task_count,
    );
    let mut receipt = Receipt {
        schema: RECEIPT_SCHEMA,
        composition_blake3: digest(&(
            &parts.composition.bindings,
            parts.composition.protected_effect_count,
            parts.composition.tool_call_count,
            parts.composition.resource_bytes,
            &parts.composition.authority_epoch_blake3,
        ))?,
        effect_policy_blake3: digest(&parts.composition.effects)?,
        stage_policies_blake3: digest(&policies)?,
        stage_authorities_blake3: digest(&authorities)?,
        stages_blake3: digest(stages)?,
        effects_blake3: digest(&(&parts.positive.effects, &parts.positive.stage_effects))?,
        controls_blake3: digest(&parts.controls)?,
        recovery_blake3: digest(&parts.crashes)?,
        rollback_blake3: digest(&parts.positive.rollback)?,
        fixture_blake3: digest(&fixture)?,
        costs_blake3: digest(&evaluation.arms)?,
        evaluation_verdict: evaluation.verdict.clone(),
        verdict: parts.verdict,
        is_production_ready: false,
        is_universal_benefit_claimed: false,
        is_safe_forgetting_claimed: false,
        is_unbounded_improvement_claimed: false,
        non_claims: super::NON_CLAIMS.to_vec(),
        receipt_blake3: String::new(),
    };
    debug_assert!(receipt.receipt_blake3.is_empty());
    receipt.receipt_blake3 = digest(&receipt)?;
    debug_assert_eq!(receipt.receipt_blake3.len(), 64);
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // The receipt builder accepts either documented bounded campaign verdict.
    #[test]
    fn incomplete_verdict_is_in_the_receipt_verdict_set() -> TestResult {
        let campaign = super::super::evaluate()?;
        let receipt = build(Parts {
            composition: &campaign.composition,
            positive: &campaign.positive,
            controls: &campaign.controls,
            crashes: &campaign.crashes,
            evaluation: &campaign.evaluation,
            verdict: super::super::INCOMPLETE,
        })?;

        assert_eq!(receipt.verdict, super::super::INCOMPLETE);
        Ok(())
    }
}
