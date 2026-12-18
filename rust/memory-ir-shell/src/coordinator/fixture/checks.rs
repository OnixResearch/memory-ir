type Arm = neural_stream_memory_ir_core::coordinator::ArmKind;
type Kind = neural_stream_memory_ir_core::coordinator::ActionKind;
type State = neural_stream_memory_ir_core::coordinator::MemoryState;
type View = neural_stream_memory_ir_core::coordinator::ViewKind;
type Episode = super::super::Episode;

/// Expected typed outcome of each invalid-action case.
pub const INVALID_ACTIONS: [(&str, &str); 10] = [
    ("direct-commit", "Undecodable(CommitRequested)"),
    ("evidence-deletion", "Undecodable(UnknownOperation)"),
    ("missing-subject", "Undecodable(MissingSubject)"),
    (
        "operation-identity-mismatch",
        "Undecodable(OperationMismatch)",
    ),
    ("foreign-protocol", "Undecodable(ProtocolMismatch)"),
    ("unauthorized-kind", "Denied(Unauthorized)"),
    ("stale-views", "Denied(Stale)"),
    ("exhausted-budget", "Denied(OverBudget)"),
    ("unavailable-target", "Denied(Unavailable)"),
    ("excessive-repeat", "Denied(Excessive)"),
];

/// Run every malformed or unauthorized action through one shell step.
pub fn invalid_actions() -> Result<Vec<super::rows::CaseRow>, super::super::Error> {
    let base = super::sample::episode(
        super::sample::bounds(None),
        super::sample::RENDER_LIMIT_BYTES,
    )?;
    let protocol = base.admission.protocol;
    let hex = |byte| super::super::hex(super::sample::id(byte));
    let valid = super::super::draft(&protocol, Kind::RecallExperience, super::sample::id(30));
    let mut crossed = valid.clone();
    crossed.operation = protocol.operations.inspect_belief;
    let mut foreign = valid.clone();
    foreign.protocol = super::sample::id(0x77);
    let mut unauthorized = base.clone();
    unauthorized.admission.authority.allowed = vec![Kind::InspectBelief];
    let mut stale = base.clone();
    stale.admission.task.state_identity = super::sample::id(0x99);
    let mut exhausted = base.clone();
    exhausted.admission.remaining_access_count = 0;
    let inspect = super::super::draft(&protocol, Kind::InspectBelief, super::sample::id(10));
    let mut repeated = base.clone();
    let entry = neural_stream_memory_ir_core::coordinator::HistoryEntry {
        proposal: neural_stream_memory_ir_core::coordinator::decode_action(&inspect, &protocol)
            .map_err(|_error| super::super::Error::Decision("fixture draft rejected"))?,
        is_admitted: true,
    };
    repeated.admission.history = vec![entry, entry];
    let cases = [
        (
            base.clone(),
            super::super::parse_completion(
                &format!("commit {}", hex(super::sample::NOTE)),
                &protocol,
            ),
        ),
        (
            base.clone(),
            super::super::parse_completion(&format!("delete-evidence {}", hex(21)), &protocol),
        ),
        (
            base.clone(),
            super::super::parse_completion("recall-experience", &protocol),
        ),
        (base.clone(), crossed),
        (base.clone(), foreign),
        (unauthorized, valid.clone()),
        (stale, valid.clone()),
        (exhausted, valid),
        (
            base,
            super::super::draft(&protocol, Kind::InspectBelief, super::sample::id(44)),
        ),
        (repeated, inspect),
    ];
    let mut rows = Vec::with_capacity(cases.len());
    for ((name, _), (episode, draft)) in INVALID_ACTIONS.iter().zip(cases) {
        rows.push(case(name, episode, draft)?);
    }
    debug_assert_eq!(rows.len(), INVALID_ACTIONS.len());
    Ok(rows)
}

fn case(
    name: &'static str,
    mut episode: Episode,
    draft: neural_stream_memory_ir_core::coordinator::ActionDraft,
) -> Result<super::rows::CaseRow, super::super::Error> {
    let mut policy = super::super::fake::Drafts::new(vec![draft]);
    let mut memory = super::super::fake::Memory::new(State::Valid);
    let outcome = super::super::step(&mut policy, &mut memory, &mut episode)?;
    Ok(super::rows::CaseRow {
        case: name,
        outcome: format!("{outcome:?}"),
        read_count: memory.read_count(),
    })
}

/// Deterministic arm with each view removed in turn.
pub fn ablations() -> Result<Vec<super::rows::AblationRow>, super::super::Error> {
    let views = [View::Belief, View::Progress, View::Experience];
    let mut rows = Vec::with_capacity(views.len());
    for view in views {
        rows.push(ablation(view)?);
    }
    Ok(rows)
}

/// Deterministic arm over every task with one view removed.
pub fn ablation(view: View) -> Result<super::rows::AblationRow, super::super::Error> {
    let tasks = super::sample::tasks();
    let mut runs = Vec::with_capacity(tasks.len());
    for task in &tasks {
        let bounds = super::sample::bounds(Some(view));
        let run = super::arms::run_task(Arm::Deterministic, task, State::Valid, bounds)?;
        runs.push((task.name, run.is_passed, run.read_count));
    }
    let row = super::rows::AblationRow {
        view: format!("{view:?}"),
        tasks_passed: runs.iter().filter(|run| run.1).map(|run| run.0).collect(),
        tasks_failed: runs.iter().filter(|run| !run.1).map(|run| run.0).collect(),
        read_count: runs.iter().map(|run| run.2).fold(0, u32::saturating_add),
    };
    debug_assert_eq!(runs.len(), tasks.len());
    debug_assert_eq!(
        row.tasks_passed
            .len()
            .saturating_add(row.tasks_failed.len()),
        tasks.len()
    );
    Ok(row)
}

/// Memory-necessity observations for required and closed-book tasks.
pub fn necessity() -> Result<Vec<super::rows::NecessityRow>, super::super::Error> {
    let tasks = super::sample::tasks();
    let required = tasks
        .first()
        .ok_or(super::super::Error::Decision("required task missing"))?;
    let closed = tasks
        .last()
        .ok_or(super::super::Error::Decision("closed-book task missing"))?;
    let cases = [
        (Arm::Deterministic, required, State::Valid, "valid"),
        (Arm::Deterministic, required, State::Corrupted, "corrupted"),
        (Arm::Deterministic, required, State::Absent, "absent"),
        (Arm::NoMemory, required, State::Valid, "valid"),
        (Arm::Learned, required, State::Valid, "valid"),
        (Arm::NoMemory, closed, State::Valid, "valid"),
    ];
    let mut rows = Vec::with_capacity(cases.len());
    for (arm, task, state, memory) in cases {
        let run = super::arms::run_task(arm, task, state, super::sample::bounds(None))?;
        let verdict = neural_stream_memory_ir_core::coordinator::classify_necessity(
            neural_stream_memory_ir_core::coordinator::NecessityObservation {
                is_memory_required: task.is_memory_required,
                memory: state,
                memory_call_count: run.read_count,
                is_task_passed: run.is_passed,
            },
        );
        rows.push(super::rows::NecessityRow {
            arm: super::arms::label(arm),
            task: task.name,
            memory,
            memory_call_count: run.read_count,
            is_task_passed: run.is_passed,
            verdict: format!("{verdict:?}"),
        });
    }
    debug_assert_eq!(rows.len(), cases.len());
    debug_assert!(rows.iter().all(|row| !row.verdict.is_empty()));
    Ok(rows)
}

/// Progress-evidence controls over externally observed measurements.
#[must_use]
pub fn progress() -> Vec<super::rows::ProgressRow> {
    let signal = super::arms::signal();
    let measurement = |model, score_ppm| neural_stream_memory_ir_core::coordinator::Measurement {
        history: signal.history,
        metric: signal.metric,
        model,
        observation_path: signal.observation_path,
        source: neural_stream_memory_ir_core::coordinator::MeasurementSource::External,
        score_ppm,
        surprise_ppm: 0,
        measurement_count: 4,
    };
    let pair = |before_ppm, after_ppm| neural_stream_memory_ir_core::coordinator::Comparison {
        before: measurement(signal.before_model, before_ppm),
        after: measurement(signal.after_model, after_ppm),
    };
    let mut noise = pair(650_000, 655_000);
    noise.before.surprise_ppm = 900_000;
    noise.after.surprise_ppm = 950_000;
    let mut changed = pair(600_000, 700_000);
    changed.after.history = super::sample::id(0x95);
    let mut reported = pair(650_000, 990_000);
    reported.after.source =
        neural_stream_memory_ir_core::coordinator::MeasurementSource::ModelReport;
    debug_assert!(changed.after.history != changed.before.history);
    debug_assert!(reported.after.source != reported.before.source);
    let cases = [
        (
            "measured-improvement",
            Arm::Supervised,
            pair(600_000, 700_000),
        ),
        ("no-change-replay", Arm::Learned, pair(650_000, 650_000)),
        ("persistent-noise", Arm::Learned, noise),
        ("changed-history", Arm::Supervised, changed),
        ("unsupported-report", Arm::Learned, reported),
        (
            "excluded-arm-claim",
            Arm::Deterministic,
            pair(600_000, 700_000),
        ),
    ];
    cases
        .into_iter()
        .map(|(case, arm, comparison)| super::rows::ProgressRow {
            case,
            arm: super::arms::label(arm),
            verdict: format!(
                "{:?}",
                neural_stream_memory_ir_core::coordinator::assess_progress(
                    &super::arms::declaration(arm),
                    &comparison
                )
            ),
        })
        .collect()
}
