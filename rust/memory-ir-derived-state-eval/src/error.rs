/// Deterministic refusal to evaluate a fixture.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// The scenario has no artifacts, checkpoints, or queries.
    EmptyScenario,
    /// The scenario exceeds a harness bound.
    TooLarge {
        /// Bounded resource.
        resource: &'static str,
    },
    /// A scenario, artifact, query, or checkpoint name, key, or value is empty.
    EmptyText {
        /// Field that holds the empty text.
        field: &'static str,
    },
    /// Two artifacts, queries, or checkpoints share one name, or one query
    /// repeats a family.
    Duplicate {
        /// Repeated name, or the query that repeats a family.
        name: &'static str,
    },
    /// An edge, event, or query names an artifact or key the scenario lacks.
    Unknown {
        /// Unresolved name.
        name: &'static str,
    },
    /// An event introduces or retracts an artifact that is not a record.
    NotARecord {
        /// Offending artifact.
        artifact: &'static str,
    },
    /// A record is introduced twice, or retracted twice or before it was
    /// introduced.
    RecordLifecycle {
        /// Offending record.
        artifact: &'static str,
    },
    /// An edge loops on one artifact, repeats a linked source, target, and
    /// relation, unlinks an absent edge, or touches a record not yet introduced.
    EdgeLifecycle {
        /// Edge source.
        source: &'static str,
        /// Edge target.
        target: &'static str,
    },
    /// The dependency edges form a cycle after a checkpoint's events.
    Cycle {
        /// Checkpoint whose edges cycle.
        checkpoint: &'static str,
    },
    /// A computed state feeds a stored artifact, which would need a stored
    /// copy of a question-time state.
    ComputedInput {
        /// Computed source.
        artifact: &'static str,
    },
    /// A resolution breaks a conflict-policy precondition: fewer than two or
    /// more than 64 claims, an input that is not a claim record, claims with
    /// unequal, zero, or over-64 minimum support, an edge into it other than
    /// `DerivedFrom`, its own support requirement, a claim set that changes
    /// after the first checkpoint, or a claim with more than 64 supports or
    /// counterexamples or one source that both supports and contradicts it.
    Resolution {
        /// Offending resolution.
        artifact: &'static str,
    },
    /// A query names no family to ask for.
    EmptyFamilies {
        /// Offending query.
        query: &'static str,
    },
    /// A gold answer's support is too large for exact witness enumeration.
    SupportTooLarge {
        /// Query whose support is too large.
        query: &'static str,
    },
    /// No subset of a gold answer's support derives that answer through
    /// states that each hold at the checkpoint with the same value.
    NoWitness {
        /// Query without a witness.
        query: &'static str,
    },
    /// The invalidation planner refused a replayed graph.
    Graph(neural_stream_memory_ir_planner_core::GraphError),
    /// The conflict policy refused a replayed decision.
    Policy(neural_stream_memory_ir_policy_core::resolution::PolicyError),
    /// The conflict policy left a conflict unresolved for want of authority,
    /// or named a claim outside the resolution.
    PolicyUnavailable,
    /// The query core refused a replayed retrieval.
    Query(neural_stream_memory_ir_query_core::query::Error),
    /// A contracts-core constructor refused a fixture value.
    Domain(neural_stream_memory_ir_contracts_core::DomainError),
    /// A contracts-core payload text refused a fixture value.
    Payload(neural_stream_memory_ir_contracts_core::contracts::PayloadError),
}

impl From<neural_stream_memory_ir_planner_core::GraphError> for Error {
    fn from(error: neural_stream_memory_ir_planner_core::GraphError) -> Self {
        Self::Graph(error)
    }
}

impl From<neural_stream_memory_ir_policy_core::resolution::PolicyError> for Error {
    fn from(error: neural_stream_memory_ir_policy_core::resolution::PolicyError) -> Self {
        Self::Policy(error)
    }
}

impl From<neural_stream_memory_ir_query_core::query::Error> for Error {
    fn from(error: neural_stream_memory_ir_query_core::query::Error) -> Self {
        Self::Query(error)
    }
}

impl From<neural_stream_memory_ir_contracts_core::DomainError> for Error {
    fn from(error: neural_stream_memory_ir_contracts_core::DomainError) -> Self {
        Self::Domain(error)
    }
}

impl From<neural_stream_memory_ir_contracts_core::contracts::PayloadError> for Error {
    fn from(error: neural_stream_memory_ir_contracts_core::contracts::PayloadError) -> Self {
        Self::Payload(error)
    }
}
