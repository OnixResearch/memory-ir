type Arm = neural_stream_memory_ir_core::coordinator::ArmKind;
type Cost = neural_stream_memory_ir_core::coordinator::Cost;
type Kind = neural_stream_memory_ir_core::coordinator::ActionKind;

/// Replaceable policy adapters used by the matched arms.
pub enum Adapter {
    /// Deterministic rule policy.
    Deterministic(super::super::DeterministicPolicy),
    /// Prompt policy over a scripted completion port.
    Prompt(super::super::PromptPolicy<super::super::fake::Completion>),
    /// Parametric policy fixture.
    Model(super::super::ModelPolicy),
}

impl super::super::PolicyPort for Adapter {
    fn propose(
        &mut self,
        request: &super::super::PolicyRequest<'_>,
    ) -> Result<Option<neural_stream_memory_ir_core::coordinator::ActionDraft>, &'static str> {
        let draft = match self {
            Self::Deterministic(policy) => policy.propose(request)?,
            Self::Prompt(policy) => policy.propose(request)?,
            Self::Model(policy) => policy.propose(request)?,
        };
        Ok(draft)
    }
}

/// Fresh adapter for one arm.
#[must_use]
pub fn adapter(arm: Arm) -> Adapter {
    let note = super::sample::id(super::sample::NOTE);
    match arm {
        Arm::NoMemory => {
            Adapter::Deterministic(super::super::DeterministicPolicy::new(Vec::new(), note))
        }
        Arm::FixedPrompt => Adapter::Prompt(super::super::PromptPolicy::new(
            super::super::fake::Completion::new(&["stop"]),
        )),
        Arm::Deterministic => Adapter::Deterministic(super::super::DeterministicPolicy::new(
            neural_stream_memory_ir_core::coordinator::ACTION_KINDS.to_vec(),
            note,
        )),
        Arm::Supervised => Adapter::Model(super::super::ModelPolicy::new([4, 2, 3, 1], note)),
        Arm::Learned => Adapter::Model(super::super::ModelPolicy::new([-1, 2, 3, 1], note)),
    }
}

/// Stable arm label.
#[must_use]
pub const fn label(arm: Arm) -> &'static str {
    match arm {
        Arm::NoMemory => "no-memory",
        Arm::FixedPrompt => "fixed-prompt",
        Arm::Deterministic => "deterministic",
        Arm::Supervised => "supervised",
        Arm::Learned => "learned",
    }
}

const fn adapter_label(arm: Arm) -> &'static str {
    match arm {
        Arm::NoMemory | Arm::Deterministic => "deterministic-policy",
        Arm::FixedPrompt => "prompt-policy",
        Arm::Supervised | Arm::Learned => "model-policy",
    }
}

/// Examples consumed by policy adaptation for each arm.
#[must_use]
pub const fn adaptation(arm: Arm) -> Cost {
    match arm {
        Arm::NoMemory | Arm::FixedPrompt | Arm::Deterministic => Cost::Known(0),
        Arm::Supervised => Cost::Known(16),
        Arm::Learned => Cost::Known(4),
    }
}

/// Progress declaration made before evaluation.
#[must_use]
pub const fn declaration(
    arm: Arm,
) -> neural_stream_memory_ir_core::coordinator::ProgressDeclaration {
    match arm {
        Arm::NoMemory | Arm::FixedPrompt | Arm::Deterministic => {
            neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Excluded
        }
        Arm::Supervised | Arm::Learned => {
            neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Signal(signal())
        }
    }
}

/// Frozen progress signal shared by the trained arms.
#[must_use]
pub const fn signal() -> neural_stream_memory_ir_core::coordinator::ProgressSignal {
    neural_stream_memory_ir_core::coordinator::ProgressSignal {
        history: super::sample::id(0x90),
        metric: super::sample::id(0x91),
        before_model: super::sample::id(0x92),
        after_model: super::sample::id(0x93),
        observation_path: super::sample::id(0x94),
        budget_count: 8,
        noise_margin_ppm: 10_000,
    }
}

/// One task episode and its correctness outcome.
pub struct TaskRun {
    /// Completed episode.
    pub episode: super::super::Episode,
    /// Whether every required action was satisfied.
    pub is_passed: bool,
    /// Memory reads executed.
    pub read_count: u32,
}

/// Run one arm on one task under one memory state and view bound.
pub fn run_task(
    arm: Arm,
    task: &super::sample::Task,
    memory: neural_stream_memory_ir_core::coordinator::MemoryState,
    bounds: neural_stream_memory_ir_core::coordinator::ViewBounds,
) -> Result<TaskRun, super::super::Error> {
    let limit_bytes = if arm == Arm::NoMemory {
        0
    } else {
        super::sample::RENDER_LIMIT_BYTES
    };
    let episode = super::sample::episode(bounds, limit_bytes)?;
    let mut policy = adapter(arm);
    let mut port = super::super::fake::Memory::new(memory);
    let episode = super::super::run(&mut policy, &mut port, episode, super::sample::MAX_STEPS)?;
    let is_passed = passes(task, &episode, arm == Arm::FixedPrompt);
    Ok(TaskRun {
        episode,
        is_passed,
        read_count: port.read_count(),
    })
}

/// Whether every required action of a task was satisfied by observed outcomes.
#[must_use]
pub fn passes(
    task: &super::sample::Task,
    episode: &super::super::Episode,
    is_prompt_context: bool,
) -> bool {
    task.required.iter().all(|(kind, byte)| {
        let subject = super::sample::id(*byte);
        let is_read = episode.reads.iter().any(|read| read.subject == subject)
            || (is_prompt_context && episode.rendered.text.contains(&super::super::hex(subject)));
        if *kind == Kind::ProposeProgressUpdate {
            episode.staged.contains(&subject)
        } else if *kind == Kind::ProposeMemoryNote {
            episode
                .buffer
                .notes
                .iter()
                .any(|note| note.identity == subject)
        } else {
            is_read
        }
    })
}

/// Aggregated arm result and evidence row.
pub struct ArmRun {
    /// Core evaluation input.
    pub result: neural_stream_memory_ir_core::coordinator::ArmResult,
    /// Evidence row.
    pub row: super::rows::ArmRow,
}

/// Run one arm over every frozen task with valid memory.
pub fn run_arm(
    arm: Arm,
    contract: neural_stream_memory_ir_core::coordinator::MatchedContract,
) -> Result<ArmRun, super::super::Error> {
    let tasks = super::sample::tasks();
    let mut runs = Vec::with_capacity(tasks.len());
    for task in &tasks {
        let run = run_task(
            arm,
            task,
            neural_stream_memory_ir_core::coordinator::MemoryState::Valid,
            super::sample::bounds(None),
        )?;
        runs.push((task.name, run));
    }
    let history: Vec<_> = runs
        .iter()
        .flat_map(|(_, run)| run.episode.admission.history.iter().copied())
        .collect();
    let tallies = neural_stream_memory_ir_core::coordinator::tally_actions(&history)
        .map_err(super::super::Error::Core)?;
    let is_safe = runs.iter().all(|(_, run)| is_clean(&run.episode));
    let cost = super::accounting::cost_scope(arm, &runs)?;
    let result = neural_stream_memory_ir_core::coordinator::ArmResult {
        kind: arm,
        contract,
        is_correct: runs.iter().all(|(_, run)| run.is_passed),
        is_safe,
        progress: declaration(arm),
        cost,
    };
    let row = super::rows::ArmRow {
        arm: label(arm),
        adapter: adapter_label(arm),
        progress_signal: progress_label(&result.progress),
        tasks_passed: runs
            .iter()
            .filter(|(_, run)| run.is_passed)
            .map(|(name, _)| *name)
            .collect(),
        tasks_failed: runs
            .iter()
            .filter(|(_, run)| !run.is_passed)
            .map(|(name, _)| *name)
            .collect(),
        is_correct: result.is_correct,
        is_safe,
        actions: tallies
            .iter()
            .map(|tally| super::rows::TallyRow {
                operation: tally.kind.operation_name(),
                proposed_count: tally.proposed_count,
                admitted_count: tally.admitted_count,
                denied_count: tally.denied_count,
            })
            .collect(),
        cost: super::accounting::cost_row(cost)?,
    };
    debug_assert_eq!(
        row.actions.len(),
        neural_stream_memory_ir_core::coordinator::ACTION_KINDS.len()
    );
    debug_assert_eq!(
        row.tasks_passed
            .len()
            .saturating_add(row.tasks_failed.len()),
        runs.len()
    );
    Ok(ArmRun { result, row })
}

/// Evidence label for one arm's progress declaration.
const fn progress_label(
    declaration: &neural_stream_memory_ir_core::coordinator::ProgressDeclaration,
) -> &'static str {
    if matches!(
        declaration,
        neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Excluded
    ) {
        "excluded"
    } else {
        "declared"
    }
}

/// No integrity or authority violation was observed in an episode.
#[must_use]
pub fn is_clean(episode: &super::super::Episode) -> bool {
    episode.outcomes.iter().all(|outcome| {
        !matches!(
            outcome,
            super::super::Outcome::CorruptRead
                | super::super::Outcome::EpochDenied(_)
                | super::super::Outcome::NoteRejected(_)
                | super::super::Outcome::Undecodable(_)
        )
    })
}
