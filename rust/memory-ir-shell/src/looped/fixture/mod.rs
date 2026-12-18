//! Deterministic fake-runtime campaign for the Ouro adapter boundary.

mod accounting;
mod boundary;
/// Deterministic fake generation runtime.
pub mod fake;
mod model;
mod registry;
/// Deterministic pilot registry, settings, traces, and proposals.
pub mod sample;

pub use boundary::{Attempt, attempt, scripted};
pub use model::{AccountingRow, Campaign, Control, IntegrationRow, PilotRow};

type Member = neural_stream_memory_ir_core::looped::CohortMember;
type Escalation = neural_stream_memory_ir_core::looped::Escalation;
type Denial = neural_stream_memory_ir_core::looped::EscalationDenial;

/// Required 1.4B fixed-depth arms: two checkpoints at depths one through four.
pub const REQUIRED_ARMS: u8 = 8;

/// Run the bounded looped-adapter campaign.
pub fn evaluate() -> Result<Campaign, crate::patch::Error> {
    let pilot = registry::pilot_rows();
    let decision = pilot_decision(&pilot);
    let work = accounting::evaluate();
    let integration = boundary::evaluate()?;
    let mut controls = registry::controls();
    controls.extend(integration.controls);
    controls.extend(work.controls);
    controls.extend(decision_controls(decision));
    let is_all_passed = controls.iter().all(|control| control.is_passed);
    debug_assert_eq!(pilot.len(), 3);
    debug_assert!(!controls.is_empty());
    Ok(Campaign {
        schema: "neural-stream.looped-model-adapter-campaign.v1",
        pilot,
        decision: model::decision_label(decision),
        accounting: work.rows,
        integration: integration.integration,
        controls,
        is_all_passed,
        non_claims: vec![
            "the fake runtime does not execute Ouro weights or custom code",
            "post-hoc intermediate selection is not observed early termination",
            "fixture accounting values are synthetic, not runtime measurements",
            "a blocked decision is not evidence about Ouro quality",
        ],
    })
}

/// Core decision for the design-pinned pilot from its admission rows.
#[must_use]
pub fn pilot_decision(pilot: &[PilotRow]) -> neural_stream_memory_ir_core::looped::Decision {
    let admitted = pilot
        .iter()
        .filter(|row| row.member != model::member_label(Member::UpperBound))
        .filter(|row| row.admission == "admitted")
        .count();
    neural_stream_memory_ir_core::looped::decide_adapter(
        neural_stream_memory_ir_core::looped::DecisionFacts {
            required_sources: 2,
            admitted_sources: u8::try_from(admitted).map_or(0, core::convert::identity),
            is_runtime_observed: sample::runtime_smoke_observed(),
            required_arms: REQUIRED_ARMS,
            completed_arms: 0,
            winning_arms: 0,
        },
    )
}

pub(super) fn decision_controls(
    decision: neural_stream_memory_ir_core::looped::Decision,
) -> Vec<Control> {
    let losing = neural_stream_memory_ir_core::looped::DecisionFacts {
        required_sources: 2,
        admitted_sources: 2,
        is_runtime_observed: true,
        required_arms: REQUIRED_ARMS,
        completed_arms: REQUIRED_ARMS,
        winning_arms: 0,
    };
    debug_assert!(losing.completed_arms == losing.required_arms);
    debug_assert!(losing.winning_arms == 0 && losing.admitted_sources == losing.required_sources);
    let mut controls = vec![control(
        "pilot-decision-blocked",
        decision
            == neural_stream_memory_ir_core::looped::Decision::Blocked(
                neural_stream_memory_ir_core::looped::BlockReason::EvaluationIncomplete,
            ),
    )];
    controls.extend(escalation_controls());
    controls.push(control(
        "all-arms-lose-not-adopted",
        neural_stream_memory_ir_core::looped::decide_adapter(losing)
            == neural_stream_memory_ir_core::looped::Decision::NotAdopted,
    ));
    controls
}

/// Upper-bound escalation controls over single fixed-depth arm outcomes.
pub(super) fn escalation_controls() -> Vec<Control> {
    let target_ppm = 800_000;
    let outcome =
        |member, is_eligible, quality_ppm| neural_stream_memory_ir_core::looped::ArmOutcome {
            member,
            depth: 4,
            is_completed: true,
            is_eligible,
            quality_ppm,
        };
    let ineligible = outcome(Member::ThinkingCandidate, false, 999_000);
    let met = outcome(Member::BaseControl, true, target_ppm);
    let missed = outcome(Member::ThinkingCandidate, true, 700_000);
    let upper = outcome(Member::UpperBound, true, missed.quality_ppm);
    debug_assert!(!ineligible.is_eligible && ineligible.quality_ppm >= target_ppm);
    debug_assert!(met.quality_ppm >= target_ppm && missed.quality_ppm < target_ppm);
    let no_eligible =
        neural_stream_memory_ir_core::looped::decide_escalation(&[ineligible], target_ppm);
    let target_met = neural_stream_memory_ir_core::looped::decide_escalation(&[met], target_ppm);
    let eligible_miss =
        neural_stream_memory_ir_core::looped::decide_escalation(&[missed], target_ppm);
    let self_justified =
        neural_stream_memory_ir_core::looped::decide_escalation(&[upper], target_ppm);
    vec![
        control(
            "upper-bound-denied-without-eligible-result",
            no_eligible == Escalation::Denied(Denial::NoEligibleResult),
        ),
        control(
            "upper-bound-denied-when-target-met",
            target_met == Escalation::Denied(Denial::TargetMet),
        ),
        control(
            "upper-bound-permitted-on-eligible-miss",
            eligible_miss == Escalation::Permitted,
        ),
        control(
            "upper-bound-self-justification-denied",
            self_justified == Escalation::Denied(Denial::UpperBoundEvidence),
        ),
    ]
}

const fn control(name: &'static str, is_passed: bool) -> Control {
    Control { name, is_passed }
}
