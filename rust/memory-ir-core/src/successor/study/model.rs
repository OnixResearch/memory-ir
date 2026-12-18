/// Finite data-only compiler. Each field is in 0..3.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Program {
    /// Memory selection policy.
    pub retrieval: u8,
    /// Descendant proposal rotation policy.
    pub proposal: u8,
}

/// Admitted synthetic evidence record, without evaluator outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Record {
    /// Query key.
    pub key: u16,
    /// Memory value.
    pub value: u16,
    /// Explicit record sequence.
    pub sequence: u16,
    /// External source admission fact.
    pub is_verified: bool,
    /// External retraction fact.
    pub is_retracted: bool,
}

/// Candidate-visible task input only. Oracle answers are not part of this type.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Input {
    /// Exact queried key.
    pub key: u16,
    /// Immutable evidence in recorded order.
    pub records: alloc::vec::Vec<Record>,
}

/// Actual deterministic compiler output and measured logical work.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Output {
    /// Materialized memory value or abstention.
    pub memory: Option<u16>,
    /// Downstream answer or abstention.
    pub answer: Option<u16>,
    /// Record examinations performed by the compiler.
    pub examinations: u32,
}

/// Complete replay contract supplied by the external evaluator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contract {
    /// Exact frozen experiment.
    pub experiment: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact ordered evidence identity.
    pub evidence: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact task family and order identity.
    pub tasks: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Permitted tools identity, including an explicitly empty tool set.
    pub tools: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fixed effect-mock contract identity.
    pub mocks: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable external evaluation roots.
    pub roots: crate::successor::TrustRoots,
    /// Maximum compiler invocations.
    pub call_limit_count: neural_stream_memory_ir_contracts_core::ItemCount,
    /// Maximum record examinations.
    pub examination_limit_count: neural_stream_memory_ir_contracts_core::ItemCount,
}

/// Observed logical work. Wall time and CPU instruction counts are not inferred.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Work {
    /// Compiler invocations.
    pub calls: u32,
    /// Record examinations.
    pub examinations: u32,
    /// Model calls, zero in the data-only cohort.
    pub model_calls: u32,
    /// Tool calls, zero in the data-only cohort.
    pub tool_calls: u32,
}

/// External replay observation, not a promotion capability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Complete replay contract.
    pub contract: Contract,
    /// Exact interpreted compiler.
    pub program: Program,
    /// One actual output per task in order.
    pub outputs: alloc::vec::Vec<Output>,
    /// Actual counted work.
    pub work: Work,
}

/// Separate memory and downstream correctness counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Score {
    /// Evaluated task count.
    pub tasks: u32,
    /// Exact memory matches.
    pub memory_correct: u32,
    /// Exact downstream answer matches.
    pub answer_correct: u32,
}

/// Role-labelled productivity totals prevent positional gain swaps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gains {
    /// Observed parent productivity.
    pub parent: u32,
    /// Observed candidate productivity.
    pub candidate: u32,
}
