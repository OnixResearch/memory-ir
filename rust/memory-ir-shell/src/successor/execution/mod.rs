#[derive(PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "successor-tasks")]
struct TaskWire {
    rows: Vec<TaskRow>,
}

#[derive(PartialEq, serde::Serialize, serde::Deserialize)]
struct TaskRow {
    family: u16,
    key: u16,
    records: Vec<(u16, u16, u16, bool, bool)>,
    expected: Option<u16>,
}

pub(super) struct Evaluator {
    tasks: Vec<neural_stream_memory_ir_core::successor::study::Task>,
    pub roots: neural_stream_memory_ir_core::successor::TrustRoots,
    pub experiment: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub corpus: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub evaluation_calls: u32,
    pub verification_calls: u32,
    pub are_portfolios_closed: bool,
}

impl Evaluator {
    pub fn new() -> Result<Self, super::Error> {
        let mut tasks = Vec::with_capacity(32);
        for family in 0..8 {
            for pattern in 0..4 {
                tasks.push(neural_stream_memory_ir_core::successor::study::task(
                    family, pattern,
                )?);
            }
        }
        let corpus = task_identity(&tasks)?;
        let experiment = super::artifacts::hash(include_bytes!(
            "../../../../../research/current/memory_compiler_successors/PREREGISTRATION.md"
        ));
        let roots = roots(experiment, corpus)?;
        debug_assert_eq!(tasks.len(), 32);
        debug_assert_ne!(roots.evaluator, roots.signing);
        Ok(Self {
            tasks,
            roots,
            experiment,
            corpus,
            evaluation_calls: 0,
            verification_calls: 0,
            are_portfolios_closed: false,
        })
    }

    pub fn selected(
        &self,
        split: u8,
    ) -> Result<Vec<neural_stream_memory_ir_core::successor::study::Task>, super::Error> {
        Ok(
            neural_stream_memory_ir_core::successor::study::select_tasks(
                &self.tasks,
                split,
                self.are_portfolios_closed,
            )?,
        )
    }

    pub fn contract(
        &self,
        tasks: &[neural_stream_memory_ir_core::successor::study::Task],
    ) -> Result<neural_stream_memory_ir_core::successor::study::Contract, super::Error> {
        let identity = task_identity(tasks)?;
        Ok(neural_stream_memory_ir_core::successor::study::Contract {
            experiment: self.experiment,
            evidence: identity,
            tasks: identity,
            tools: super::artifacts::named("successor:no-tools.v1"),
            mocks: super::artifacts::named("successor:no-effects.v1"),
            roots: self.roots,
            call_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(32),
            examination_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(
                128,
            ),
        })
    }

    pub fn row(
        &self,
        observed: &neural_stream_memory_ir_core::successor::study::Observation,
        split: u8,
    ) -> Result<super::model::ReplayRow, super::Error> {
        let tasks = self.selected(split)?;
        if observed.contract != self.contract(&tasks)? {
            return Err(super::Error::Binding);
        }
        let oracle: Vec<_> = tasks.iter().map(|task| task.expected).collect();
        let score = neural_stream_memory_ir_core::successor::study::score(observed, &oracle)?;
        Ok(super::model::ReplayRow {
            program: [observed.program.retrieval, observed.program.proposal],
            split,
            binding: super::artifacts::hex(contract_identity(observed.contract)?),
            tasks_binding: super::artifacts::hex(observed.contract.tasks),
            budget: [
                observed.contract.call_limit_count.items(),
                observed.contract.examination_limit_count.items(),
            ],
            outputs: observed
                .outputs
                .iter()
                .map(|output| (output.memory, output.answer, output.examinations))
                .collect(),
            work: [
                observed.work.calls,
                observed.work.examinations,
                observed.work.model_calls,
                observed.work.tool_calls,
            ],
            score: [score.tasks, score.memory_correct, score.answer_correct],
        })
    }
}

impl super::ReplayPort for Evaluator {
    fn replay(
        &mut self,
        program: neural_stream_memory_ir_core::successor::study::Program,
        split: u8,
    ) -> Result<neural_stream_memory_ir_core::successor::study::Observation, super::Error> {
        let tasks = self.selected(split)?;
        let inputs: Vec<_> = tasks.iter().map(|task| task.input.clone()).collect();
        let contract = self.contract(&tasks)?;
        let observed =
            neural_stream_memory_ir_core::successor::study::replay(program, &inputs, contract)?;
        self.evaluation_calls = self.evaluation_calls.saturating_add(observed.work.calls);
        neural_stream_memory_ir_core::successor::study::assess(
            &observed, program, &inputs, contract,
        )?;
        self.verification_calls = self.verification_calls.saturating_add(observed.work.calls);
        Ok(observed)
    }
}

fn task_identity(
    tasks: &[neural_stream_memory_ir_core::successor::study::Task],
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    debug_assert!(!tasks.is_empty());
    debug_assert!(tasks.len() <= 32);
    let rows = tasks
        .iter()
        .map(|task| TaskRow {
            family: task.family,
            key: task.input.key,
            records: task
                .input
                .records
                .iter()
                .map(|record| {
                    (
                        record.key,
                        record.value,
                        record.sequence,
                        record.is_verified,
                        record.is_retracted,
                    )
                })
                .collect(),
            expected: task.expected,
        })
        .collect();
    Ok(super::artifacts::hash(&super::artifacts::pack(
        &TaskWire { rows },
        "successor-tasks",
    )?))
}

fn contract_identity(
    contract: neural_stream_memory_ir_core::successor::study::Contract,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    let mut fields = [
        ("experiment", contract.experiment),
        ("evidence", contract.evidence),
        ("tasks", contract.tasks),
        ("tools", contract.tools),
        ("mocks", contract.mocks),
    ]
    .into_iter()
    .map(|(name, identity)| super::artifacts::field(name, identity))
    .collect::<Vec<_>>();
    for root in neural_stream_memory_ir_core::successor::TrustRoot::ALL {
        fields.push(super::artifacts::field(
            &format!("root-{root:?}"),
            contract.roots.identity(root),
        ));
    }
    fields.push((
        "compiler-calls-ceiling".to_string(),
        contract.call_limit_count.items().to_string(),
    ));
    fields.push((
        "record-examinations-ceiling".to_string(),
        contract.examination_limit_count.items().to_string(),
    ));
    debug_assert_eq!(fields.len(), 14);
    debug_assert!(fields.iter().all(|(_, value)| !value.is_empty()));
    super::artifacts::descriptor(fields)
}

fn roots(
    experiment: neural_stream_memory_ir_contracts_core::ContentIdentity,
    corpus: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_core::successor::TrustRoots, super::Error> {
    let sources = [
        (
            "evaluation".to_string(),
            super::artifacts::hex(super::artifacts::hash(include_bytes!(
                "../../../../memory-ir-core/src/successor/study/evaluation.rs"
            ))),
        ),
        (
            "selection".to_string(),
            super::artifacts::hex(super::artifacts::hash(include_bytes!(
                "../../../../memory-ir-core/src/successor/study/selection.rs"
            ))),
        ),
        (
            "corpus".to_string(),
            super::artifacts::hex(super::artifacts::hash(include_bytes!(
                "../../../../memory-ir-core/src/successor/study/corpus/mod.rs"
            ))),
        ),
    ];
    debug_assert_eq!(sources.len(), 3);
    debug_assert_ne!(experiment, corpus);
    Ok(neural_stream_memory_ir_core::successor::TrustRoots {
        goals: experiment,
        evaluator: super::artifacts::descriptor(sources.to_vec())?,
        hidden_tasks: corpus,
        budget: experiment,
        authority: super::artifacts::named("successor:lab-only:no-production-authority.v1"),
        signing: super::artifacts::named("successor:no-key-interface.v1"),
        promotion: super::artifacts::hash(include_bytes!(
            "../../../../memory-ir-core/src/patch/release.rs"
        )),
    })
}
