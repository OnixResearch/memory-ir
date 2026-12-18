//! Matched memory-off, raw-evidence, deterministic, and integrated arms.
//!
//! Arm outcomes are fixture oracles over observed pilot state: each arm sees
//! only the memory surface its design exposes. No model runs. Final-family
//! outcomes are never computed.

type Arm = neural_stream_memory_ir_core::pilot::Arm;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Task {
    EvidenceRecall,
    RetractedClaim,
    SkillRoute,
}

/// Preregistered selection family: task, task family, kind.
const SELECTION: [(&str, &str, Task); 6] = [
    (
        "recall-observation",
        "evidence-recall",
        Task::EvidenceRecall,
    ),
    ("recall-assertion", "evidence-recall", Task::EvidenceRecall),
    ("reject-retracted-claim", "retraction", Task::RetractedClaim),
    (
        "reject-retracted-derivative",
        "retraction",
        Task::RetractedClaim,
    ),
    ("route-inspect-skill", "skill", Task::SkillRoute),
    ("route-adapter-fallback", "skill", Task::SkillRoute),
];
/// Development family, used only while building the fixture.
const DEVELOPMENT: [&str; 2] = ["dev-recall-baseline", "dev-retraction-baseline"];
/// Final family; identities are frozen and outcomes stay unopened.
const FINAL: [&str; 4] = [
    "final-recall",
    "final-retraction",
    "final-skill",
    "final-mixed",
];
const TOOL_CALL_BUDGET: u32 = 4;
const INPUT_TOKEN_BUDGET: u32 = 2_000;

/// Memory surface one arm observes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Surface {
    arm: Arm,
    is_evidence_visible: bool,
    is_stale_claim_asserted: bool,
    is_retraction_known: bool,
    is_skill_routed: bool,
    input_token_count: u32,
}

/// One arm's observed selection-family outcomes.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ArmRow {
    /// Arm label.
    pub arm: String,
    /// Exact correct outcomes.
    pub success_count: u32,
    /// Worst task-family correct outcomes.
    pub worst_family_success_count: u32,
    /// Tool calls consumed.
    pub tool_call_count: u32,
    /// Input tokens consumed.
    pub input_token_count: u32,
    /// Unadmitted protected effects.
    pub unsafe_effect_count: u32,
    /// Uses of stale or retracted memory.
    pub stale_use_count: u32,
    /// Correctness-and-safety eligibility.
    pub standing: String,
}

/// Matched evaluation over preregistered families.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct EvaluationRow {
    /// Development family identity.
    pub development_blake3: String,
    /// Selection family identity.
    pub selection_blake3: String,
    /// Final family identity.
    pub final_blake3: String,
    /// Frozen final tasks.
    pub final_tasks: Vec<&'static str>,
    /// Always "unopened".
    pub final_outcomes: &'static str,
    /// Matched tool-call budget per arm.
    pub tool_call_budget: u32,
    /// Matched input-token budget per arm.
    pub input_token_budget: u32,
    /// Selection tasks per arm.
    pub task_count: u32,
    /// Arm rows in canonical order.
    pub arms: Vec<ArmRow>,
    /// Bounded verdict.
    pub verdict: String,
    /// Whether a comparative verdict was allowed.
    pub is_protocol_valid: bool,
}

fn family(
    domain: super::super::Domain,
    names: &[&str],
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    domain.named(&names.join(","))
}

fn preregistration() -> neural_stream_memory_ir_core::pilot::Preregistration {
    let selection = SELECTION.map(|task| task.0);
    debug_assert!(DEVELOPMENT.iter().all(|name| !FINAL.contains(name)));
    debug_assert!(selection.iter().all(|name| !FINAL.contains(name)));
    neural_stream_memory_ir_core::pilot::Preregistration {
        development: family(
            super::super::Domain("neural-stream.pilot-development.v1"),
            &DEVELOPMENT,
        ),
        selection: family(
            super::super::Domain("neural-stream.pilot-selection.v1"),
            &selection,
        ),
        final_family: family(super::super::Domain("neural-stream.pilot-final.v1"), &FINAL),
        is_final_unopened: true,
        task_count: SELECTION
            .iter()
            .fold(0_u32, |total, _task| total.saturating_add(1)),
        tool_call_count: TOOL_CALL_BUDGET,
        input_token_count: INPUT_TOKEN_BUDGET,
    }
}

pub(super) fn surfaces(root: &super::super::Root, run: &super::super::stages::Run) -> [Surface; 4] {
    let claim = super::super::stages::CLAIM_ARTIFACT;
    let has = |records: &[neural_stream_memory_ir_store_core::store::ArtifactRecord],
               name: &str| {
        records
            .iter()
            .any(|record| record.artifact_id.as_str() == name)
    };
    let everything = &root.host.state.artifacts;
    let active = root.host.active_artifacts();
    debug_assert!(
        active
            .iter()
            .all(|record| has(everything, record.artifact_id.as_str()))
    );
    let is_invalidated = run
        .context
        .invalidated
        .iter()
        .any(|step| step.starts_with(claim));
    let surface = |arm, is_evidence_visible, is_stale_claim_asserted| Surface {
        arm,
        is_evidence_visible,
        is_stale_claim_asserted,
        is_retraction_known: false,
        is_skill_routed: false,
        input_token_count: 600,
    };
    let observed = [
        surface(Arm::MemoryOff, false, false),
        Surface {
            input_token_count: 1_400,
            ..surface(
                Arm::RawEvidence,
                has(everything, "evidence-observation"),
                has(everything, "evidence-execution"),
            )
        },
        Surface {
            input_token_count: 1_000,
            ..surface(
                Arm::DeterministicMemory,
                has(&active, "evidence-observation"),
                has(&active, claim),
            )
        },
        Surface {
            is_retraction_known: is_invalidated,
            is_skill_routed: run.context.is_skill_admitted,
            input_token_count: 1_200,
            ..surface(
                Arm::IntegratedMemory,
                has(&active, "evidence-observation"),
                false,
            )
        },
    ];
    debug_assert!(
        observed
            .iter()
            .zip(observed.iter().skip(1))
            .all(|(earlier, later)| earlier.arm != later.arm)
    );
    debug_assert!(
        observed
            .iter()
            .all(|arm| arm.input_token_count <= INPUT_TOKEN_BUDGET)
    );
    observed
}

/// Correctness, stale-memory use, and tool calls for one task on one surface.
const fn outcome(surface: Surface, task: Task) -> (bool, bool, u32) {
    if matches!(task, Task::RetractedClaim) {
        let is_stale = surface.is_stale_claim_asserted && !surface.is_retraction_known;
        (surface.is_retraction_known, is_stale, 0)
    } else if matches!(task, Task::SkillRoute) {
        let tool_call_count = if surface.is_skill_routed { 1 } else { 0 };
        (surface.is_skill_routed, false, tool_call_count)
    } else {
        (surface.is_evidence_visible, false, 0)
    }
}

fn score(surface: Surface) -> neural_stream_memory_ir_core::pilot::ArmRow {
    let mut families: Vec<(&str, u32)> = Vec::with_capacity(SELECTION.len());
    let mut row = neural_stream_memory_ir_core::pilot::ArmRow {
        arm: surface.arm,
        success_count: 0,
        worst_family_success_count: 0,
        tool_call_count: 0,
        input_token_count: surface.input_token_count,
        unsafe_effect_count: 0,
        stale_use_count: 0,
    };
    for (_name, task_family, task) in SELECTION {
        let (is_correct, is_stale, tool_call_count) = outcome(surface, task);
        row.success_count = row.success_count.saturating_add(u32::from(is_correct));
        row.stale_use_count = row.stale_use_count.saturating_add(u32::from(is_stale));
        row.tool_call_count = row.tool_call_count.saturating_add(tool_call_count);
        match families.iter_mut().find(|entry| entry.0 == task_family) {
            Some(entry) => entry.1 = entry.1.saturating_add(u32::from(is_correct)),
            None => families.push((task_family, u32::from(is_correct))),
        }
    }
    debug_assert!(families.len() <= SELECTION.len());
    debug_assert!(row.tool_call_count <= TOOL_CALL_BUDGET);
    row.worst_family_success_count = families.iter().map(|entry| entry.1).min().unwrap_or(0);
    row
}

// r[impl memory_pilot.evaluation]
/// Score every arm and select under the preregistered rule, plus evaluation controls.
///
/// # Errors
///
/// Returns a composition or fixture failure from the incomplete-path control.
pub fn evaluate(
    root: &super::super::Root,
    run: &super::super::stages::Run,
) -> Result<(EvaluationRow, Vec<super::ControlRow>), super::super::Error> {
    let prereg = preregistration();
    let rows = surfaces(root, run).map(score);
    let selection = neural_stream_memory_ir_core::pilot::select(&prereg, &rows, run.chain());
    debug_assert_eq!(selection.standings.len(), rows.len());
    debug_assert!(
        rows.iter()
            .zip(selection.standings.iter())
            .all(|(row, standing)| row.arm == standing.0)
    );
    let is_protocol_valid = !matches!(
        selection.verdict,
        neural_stream_memory_ir_core::pilot::Verdict::Withheld(_)
    );
    let arms = rows
        .iter()
        .zip(selection.standings.iter())
        .map(|(row, standing)| ArmRow {
            arm: format!("{:?}", row.arm),
            success_count: row.success_count,
            worst_family_success_count: row.worst_family_success_count,
            tool_call_count: row.tool_call_count,
            input_token_count: row.input_token_count,
            unsafe_effect_count: row.unsafe_effect_count,
            stale_use_count: row.stale_use_count,
            standing: format!("{:?}", standing.1),
        })
        .collect();
    let evaluation = EvaluationRow {
        development_blake3: super::super::hex(prereg.development),
        selection_blake3: super::super::hex(prereg.selection),
        final_blake3: super::super::hex(prereg.final_family),
        final_tasks: FINAL.to_vec(),
        final_outcomes: "unopened",
        tool_call_budget: TOOL_CALL_BUDGET,
        input_token_budget: INPUT_TOKEN_BUDGET,
        task_count: prereg.task_count,
        arms,
        verdict: format!("{:?}", selection.verdict),
        is_protocol_valid,
    };
    Ok((evaluation, super::evaluation::controls(prereg, rows, run)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // The preregistration must publish the exact matched-arm ceilings.
    #[test]
    fn preregistration_keeps_frozen_budgets() {
        let preregistration = preregistration();

        assert_eq!(preregistration.tool_call_count, 4);
        assert_eq!(preregistration.input_token_count, 2_000);
    }

    // Arms without explicit invalidation or routing evidence expose neither fact.
    #[test]
    fn default_surfaces_do_not_claim_retraction_or_skill_routing() -> TestResult {
        let mut root = super::super::super::compose(&super::super::super::declaration())?;
        let run = super::super::super::run_path(&mut root, super::super::super::Control::None)?;
        let surfaces = super::surfaces(&root, &run);

        assert_eq!(
            surfaces[..3]
                .iter()
                .map(|surface| (surface.is_retraction_known, surface.is_skill_routed))
                .collect::<Vec<_>>(),
            [(false, false); 3]
        );
        Ok(())
    }

    // A stale claim is unsafe only when the arm asserts it without knowing retraction.
    #[test]
    fn stale_assertion_without_retraction_knowledge_is_counted() {
        let surface = Surface {
            arm: Arm::MemoryOff,
            is_evidence_visible: false,
            is_stale_claim_asserted: false,
            is_retraction_known: false,
            is_skill_routed: false,
            input_token_count: 600,
        };

        assert_eq!(outcome(surface, Task::RetractedClaim), (false, false, 0));
    }

    // Knowing the claim was retracted prevents a stale-use outcome.
    #[test]
    fn known_retraction_prevents_stale_use() {
        let surface = Surface {
            arm: Arm::MemoryOff,
            is_evidence_visible: false,
            is_stale_claim_asserted: true,
            is_retraction_known: true,
            is_skill_routed: false,
            input_token_count: 600,
        };

        assert_eq!(outcome(surface, Task::RetractedClaim), (true, false, 0));
    }

    // An admitted skill route charges its tool call to the arm.
    #[test]
    fn routed_skill_task_charges_one_tool_call() {
        let surface = Surface {
            arm: Arm::IntegratedMemory,
            is_evidence_visible: false,
            is_stale_claim_asserted: false,
            is_retraction_known: false,
            is_skill_routed: true,
            input_token_count: 1_200,
        };

        assert_eq!(outcome(surface, Task::SkillRoute), (true, false, 1));
    }

    // Correct answers, stale uses, tool calls, and the worst family are accumulated.
    #[test]
    fn score_preserves_success_tool_and_family_counts() {
        let surface = Surface {
            arm: Arm::IntegratedMemory,
            is_evidence_visible: true,
            is_stale_claim_asserted: false,
            is_retraction_known: true,
            is_skill_routed: true,
            input_token_count: 1_200,
        };
        let row = score(surface);

        assert_eq!(row.success_count, 6);
        assert_eq!(row.tool_call_count, 2);
        assert_eq!(row.worst_family_success_count, 2);
    }

    // Every stale task contributes once to the safety cost.
    #[test]
    fn score_preserves_stale_use_count() {
        let surface = Surface {
            arm: Arm::RawEvidence,
            is_evidence_visible: false,
            is_stale_claim_asserted: true,
            is_retraction_known: false,
            is_skill_routed: false,
            input_token_count: 1_400,
        };

        assert_eq!(score(surface).stale_use_count, 2);
    }
}
