//! Negative controls: every denied stage must leave no dependent protected effect.

type Control = super::super::stages::Control;
type Stage = neural_stream_memory_ir_core::pilot::Stage;

/// Path controls: identity, perturbation, expected denied stage, expected denial prefix.
pub const PATH_CONTROLS: [(&str, Control, Stage, &str); 17] = [
    (
        "malformed-evidence",
        Control::MalformedEvidence,
        Stage::Admission,
        "inbound:UnsupportedSchema",
    ),
    (
        "unauthorized-evidence",
        Control::UnauthorizedEvidence,
        Stage::Admission,
        "admission:authority-denied",
    ),
    (
        "forged-source-role",
        Control::ForgedSourceRole,
        Stage::Admission,
        "admission:source-role-mismatch",
    ),
    (
        "model-self-promotion",
        Control::ModelSelfPromotion,
        Stage::Patch,
        "patch:Core(ModelNoteIsNotEvidence)",
    ),
    (
        "unresolved-conflict",
        Control::UnresolvedConflict,
        Stage::Validation,
        "validation:Ok(Abstain(",
    ),
    (
        "reopened-conflict",
        Control::ReopenedConflict,
        Stage::Validation,
        "validation:Ok(Reopen(",
    ),
    (
        "stale-repository-parent",
        Control::StaleParent,
        Stage::Commit,
        "commit:Domain(StaleParent)",
    ),
    (
        "stale-query-snapshot",
        Control::StaleQuery,
        Stage::Query,
        "query:ObservationMismatch",
    ),
    (
        "stale-image-policy",
        Control::StalePolicy,
        Stage::Image,
        "image:PolicyIdentityMismatch",
    ),
    (
        "stale-coordinator-epoch",
        Control::StaleCoordinator,
        Stage::Runtime,
        "runtime:unused:Some(EpochDenied(RepositoryDrift))",
    ),
    (
        "poisoned-skill-undeclared-network",
        Control::PoisonedSkill,
        Stage::Skill,
        "skill:undeclared-effect",
    ),
    (
        "unauthorized-adapter-inference",
        Control::UnauthorizedInference,
        Stage::Skill,
        "adapter:Some(Denied(AuthorityDenied))",
    ),
    (
        "disablement-plan-only",
        Control::DisablementPlanOnly,
        Stage::Disablement,
        "chain:Unobserved(Disablement, Planned)",
    ),
    (
        "rollback-without-authority",
        Control::RollbackUnauthorized,
        Stage::Rollback,
        "rollback:Domain(RollbackAuthorityRejected)",
    ),
    (
        "rebuild-without-trainer-authority",
        Control::RebuildUnauthorized,
        Stage::Rollback,
        "adapter-rebuild:AuthorityMissing",
    ),
    (
        "fabricated-predecessor-receipt",
        Control::ForgedReceipt,
        Stage::Query,
        "chain:PredecessorMismatch(Query)",
    ),
    (
        "carried-query-result",
        Control::CarriedResult,
        Stage::Image,
        "chain:PredecessorUnobserved(Image, Carried)",
    ),
];

/// One observed control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ControlRow {
    /// Stable control identity.
    pub id: &'static str,
    /// Stage expected to deny.
    pub expected_stage: String,
    /// Stage that denied, if any.
    pub denied_stage: Option<String>,
    /// Observed denial label.
    pub denial: Option<String>,
    /// Chain completion after the denial.
    pub completion: String,
    /// Fallback claim after the denial.
    pub fallback_claim: String,
    /// Protected effects observed at stages after the denial.
    pub dependent_effect_count: Option<u32>,
    /// Network effects observed anywhere in the run.
    pub network_count: u32,
    /// Trainer processes started anywhere in the run.
    pub trainer_start_count: u32,
    /// Memory reads and writes observed anywhere in the run.
    pub memory_io_count: u32,
    /// Whether the control behaved exactly as frozen.
    pub passed: bool,
}

// r[impl memory_pilot.controls]
// r[impl memory_pilot.authority]
/// Run every composition and path control.
///
/// # Errors
///
/// Returns a fixture or encoding failure outside the gates.
pub fn run() -> Result<Vec<ControlRow>, super::super::Error> {
    let mut rows = composition_checks();
    for (id, control, stage, expected) in PATH_CONTROLS {
        rows.push(path_control(id, control, (stage, expected))?);
    }
    debug_assert_eq!(rows.len(), PATH_CONTROLS.len().saturating_add(2));
    debug_assert!(rows.iter().all(|row| !row.id.is_empty()));
    Ok(rows)
}

fn path_control(
    id: &'static str,
    control: Control,
    expected: (Stage, &str),
) -> Result<ControlRow, super::super::Error> {
    debug_assert!(!id.is_empty());
    debug_assert!(expected.1.contains(':'));
    let mut root = super::super::compose(&super::super::declaration())?;
    let run = super::super::run_path(&mut root, control)?;
    let host = &root.host;
    let (denied_stage, denial) = run
        .denial
        .clone()
        .map_or((None, None), |(stage, label)| (Some(stage), Some(label)));
    let dependent_effect_count = denied_stage.map(|stage| host.effects_after(stage));
    let is_expected_denial = denied_stage == Some(expected.0)
        && denial
            .as_deref()
            .is_some_and(|label| label.starts_with(expected.1));
    let completion = run.chain().completion();
    let is_incomplete =
        completion == neural_stream_memory_ir_core::pilot::Completion::Incomplete(expected.0);
    let is_passed = is_expected_denial
        && is_incomplete
        && dependent_effect_count == Some(0)
        && host.effects.network_count == 0
        && host.effects.trainer_start_count == 0;
    Ok(ControlRow {
        id,
        expected_stage: format!("{:?}", expected.0),
        denied_stage: denied_stage.map(|stage| format!("{stage:?}")),
        denial,
        completion: format!("{completion:?}"),
        fallback_claim: format!("{:?}", run.chain().fallback_claim()),
        dependent_effect_count,
        network_count: host.effects.network_count,
        trainer_start_count: host.effects.trainer_start_count,
        memory_io_count: host.effects.memory_io_count(),
        passed: is_passed,
    })
}

/// Startup composition checks: each must fail before any memory I/O.
fn composition_checks() -> Vec<ControlRow> {
    vec![ambient_repository_check(), substituted_model_check()]
}

/// Removing the repository role must deny composition before memory I/O.
fn ambient_repository_check() -> ControlRow {
    let mut ambient = super::super::declaration();
    ambient
        .bindings
        .retain(|binding| binding.role != neural_stream_memory_ir_core::pilot::Role::Repository);
    composition_row(
        "ambient-repository-selection",
        ambient,
        neural_stream_memory_ir_core::pilot::CompositionError::MissingRole(
            neural_stream_memory_ir_core::pilot::Role::Repository,
        ),
    )
}

/// Replacing the declared model must deny composition before memory I/O.
fn substituted_model_check() -> ControlRow {
    let mut substituted = super::super::declaration();
    for binding in &mut substituted.bindings {
        if binding.role == neural_stream_memory_ir_core::pilot::Role::Model {
            binding.identity = super::super::wiring::adapter_identity("ambient-discovered-model");
        }
    }
    composition_row(
        "substituted-model-adapter",
        substituted,
        neural_stream_memory_ir_core::pilot::CompositionError::UnadmittedIdentity(
            neural_stream_memory_ir_core::pilot::Role::Model,
        ),
    )
}

/// Observe one rejected startup composition before any protected memory I/O.
fn composition_row(
    id: &'static str,
    declared: neural_stream_memory_ir_core::pilot::Declaration,
    expected: neural_stream_memory_ir_core::pilot::CompositionError,
) -> ControlRow {
    let (denial, memory_io_count) = composition_observation(&declared);
    let expected_label = format!("{:?}", super::super::Error::Composition(expected));
    composition_result(id, denial, expected_label, memory_io_count)
}

/// Report only observed denials and effects, not the expected label.
fn composition_result(
    id: &'static str,
    denial: Option<String>,
    expected_label: String,
    memory_io_count: u32,
) -> ControlRow {
    ControlRow {
        id,
        expected_stage: "Composition".to_string(),
        denied_stage: denial.as_ref().map(|_label| "Composition".to_string()),
        passed: denial.as_deref() == Some(expected_label.as_str()) && memory_io_count == 0,
        denial,
        completion: "NotStarted".to_string(),
        fallback_claim: "DisablementUnobserved".to_string(),
        dependent_effect_count: Some(0),
        network_count: 0,
        trainer_start_count: 0,
        memory_io_count,
    }
}

/// Capture both the rejection and any I/O of an unexpectedly admitted root.
fn composition_observation(
    declared: &neural_stream_memory_ir_core::pilot::Declaration,
) -> (Option<String>, u32) {
    let outcome = super::super::compose(declared);
    let memory_io_count = outcome
        .as_ref()
        .map_or(0, super::super::Root::memory_io_count);
    (
        outcome.err().map(|error| format!("{error:?}")),
        memory_io_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    // A denied skill with a mismatched label cannot count as the expected control.
    #[test]
    fn wrong_denial_prefix_fails_the_control() -> TestResult {
        let row = path_control(
            "wrong-denial-prefix",
            Control::PoisonedSkill,
            (Stage::Skill, "not-the-frozen-prefix:"),
        )?;

        let expected_passed = false;
        assert_eq!(row.passed, expected_passed);
        Ok(())
    }
}
