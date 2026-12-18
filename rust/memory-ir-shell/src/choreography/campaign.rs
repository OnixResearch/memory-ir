//! Deterministic projection and consumer-boundary fixtures.

mod controls;

/// One typed local-quotation summary.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct QuotationRow {
    /// Projected role number.
    pub role: u32,
    /// Structural quotation words.
    pub words: Vec<String>,
    /// Number of typed message steps.
    pub message_steps: usize,
    /// Number of branch alternatives.
    pub branch_count: u32,
    /// Number of terminal paths.
    pub terminal_count: u32,
    /// Whether the quotation grants effect authority.
    pub has_effect_authority: bool,
}

/// One compiled critical protocol and its projected endpoint facts.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProtocolRow {
    /// Choregraph projection observation.
    pub projection: crate::choreography::ProjectionObservation,
    /// Local quotations in normalized role order.
    pub quotations: Vec<QuotationRow>,
}

/// One named positive or expected-negative control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ControlRow {
    /// Stable control name.
    pub name: &'static str,
    /// Whether the observed result matched the expected result.
    pub is_passed: bool,
}

/// Bounded communication-safety fixture report.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct FixtureReport {
    /// Report schema.
    pub schema: &'static str,
    /// Exact owner grant used by this consumer.
    pub owner_grant: &'static str,
    /// Four compiled protocol rows.
    pub protocols: Vec<ProtocolRow>,
    /// Positive and expected-negative controls.
    pub controls: Vec<ControlRow>,
    /// Bounded ChaosControl actor-loss and lost-acknowledgement campaign.
    pub recovery: crate::choreography::RecoveryCampaign,
    /// Whether every bounded control passed.
    pub is_all_passed: bool,
    /// Explicit claim boundary.
    pub claims: Vec<&'static str>,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}

/// Run the four-protocol Choregraph compatibility fixture.
pub fn evaluate() -> Result<FixtureReport, crate::choreography::ChoreographyFailure> {
    let mut protocols = Vec::with_capacity(protocol_kinds().len());
    let mut is_deterministic = true;
    for kind in protocol_kinds() {
        let compiled = crate::choreography::compile_protocol(kind)?;
        let replay = crate::choreography::compile_protocol(kind)?;
        is_deterministic &= compiled == replay;
        protocols.push(protocol_row(&compiled));
    }
    let controls = controls::rows(&protocols, is_deterministic);
    let is_all_passed = controls.iter().all(|control| control.is_passed);
    if !is_all_passed {
        return Err(crate::choreography::ChoreographyFailure::FixtureInvariant);
    }
    let recovery_protocol = crate::choreography::compile_protocol(
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
    )?;
    let recovery = crate::choreography::run_recovery_campaign(&recovery_protocol)?;
    debug_assert_eq!(protocols.len(), protocol_kinds().len());
    debug_assert!(controls.iter().all(|control| control.is_passed));
    Ok(FixtureReport {
        schema: "neural-stream.critical-memory-choreography-fixture.v1",
        owner_grant: crate::choreography::OWNER_GRANT,
        protocols,
        controls,
        recovery,
        is_all_passed,
        claims: vec![
            "bounded-role-and-message-admission",
            "deterministic-endpoint-projection",
            "typed-local-quotation-mapping",
        ],
        non_claims: vec![
            "no-neural-truth-or-goal-alignment",
            "no-runtime-delivery-guarantee",
            "no-authorization-from-message-shape",
            "no-effect-execution-or-success",
            "no-kvm-or-production-recovery-proof",
        ],
    })
}

fn protocol_row(compiled: &crate::choreography::CompiledProtocol) -> ProtocolRow {
    let mut quotations = Vec::with_capacity(compiled.quotations().len());
    for local in compiled.quotations() {
        let mut words = Vec::with_capacity(local.quotation().words().len());
        for word in local.quotation().words() {
            words.push(word.as_str().to_string());
        }
        quotations.push(QuotationRow {
            role: local.role(),
            words,
            message_steps: local.steps().len(),
            branch_count: local.branch_count(),
            terminal_count: local.terminal_count(),
            has_effect_authority: local.effect_authority(),
        });
    }
    debug_assert_eq!(quotations.len(), compiled.quotations().len());
    debug_assert!(quotations.iter().all(|row| !row.has_effect_authority));
    ProtocolRow {
        projection: compiled.observation().clone(),
        quotations,
    }
}

const fn protocol_kinds() -> [neural_stream_memory_ir_core::choreography::CriticalProtocol; 4] {
    [
        neural_stream_memory_ir_core::choreography::CriticalProtocol::MemoryPublication,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::CandidatePromotion,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::EvidenceInvalidation,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // The four fixed protocol replays must be reported as deterministic.
    #[test]
    fn evaluate_records_exact_determinism_control() {
        let report = evaluate().expect("the fixed campaign fixtures are valid");
        assert_eq!(report.controls[0].name, "four-protocol-determinism");
        assert!(report.controls[0].is_passed);
        assert!(report.is_all_passed);

        let failed_replay_control = controls::rows(&report.protocols, false);
        assert_eq!(failed_replay_control[0].name, "four-protocol-determinism");
        assert!(!failed_replay_control[0].is_passed);
    }

    // Campaign rows preserve every local quotation word in order.
    #[test]
    fn protocol_rows_copy_every_quotation_word_in_order() {
        for kind in protocol_kinds() {
            let compiled = crate::choreography::compile_protocol(kind).unwrap();
            let row = protocol_row(&compiled);
            assert_eq!(row.quotations.len(), compiled.quotations().len());
            for (actual, local) in row.quotations.iter().zip(compiled.quotations()) {
                let expected: Vec<String> = local
                    .quotation()
                    .words()
                    .iter()
                    .map(|word| word.as_str().to_owned())
                    .collect();
                assert_eq!(actual.words, expected);
            }
        }
    }
}
