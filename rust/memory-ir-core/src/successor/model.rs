/// Closed compiler mutation surfaces. Outer evaluation policy is not a surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Surface {
    /// Candidate proposal procedure.
    Proposal,
    /// Conflict reconciliation procedure.
    Reconciliation,
    /// Memory placement procedure.
    Placement,
    /// Public evaluation-support procedure, never the evaluator or required tests.
    EvaluationSupport,
    /// Evidence retrieval procedure.
    Retrieval,
    /// Memory completion procedure.
    Completion,
}

impl Surface {
    /// Complete inventory order for this contract.
    pub const ALL: [Self; 6] = [
        Self::Proposal,
        Self::Reconciliation,
        Self::Placement,
        Self::EvaluationSupport,
        Self::Retrieval,
        Self::Completion,
    ];

    pub(super) const fn index(self) -> usize {
        self as usize
    }
}

/// Complete, externally content-bound compiler inventory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Compiler {
    /// Identity of the complete inventory and compiler entrypoint contract.
    pub identity: crate::patch::CompilerIdentity,
    /// Exact components, ordered by `Surface::ALL`.
    pub components: [neural_stream_memory_ir_contracts_core::ContentIdentity; 6],
}

/// An externally observed immutable snapshot descriptor, not a writable handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Identity of the complete snapshot.
    pub identity: crate::patch::SnapshotIdentity,
    /// Exact compiler in the snapshot.
    pub compiler: crate::patch::CompilerIdentity,
    /// Repository evidence epoch shared by parent and candidate.
    pub repository_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete storage inventory identity, bound by the shell.
    pub inventory: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Outer roots observed for this snapshot.
    pub roots: super::TrustRoots,
}

/// One exact replacement and its retained research obligations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mutation {
    /// Only this compiler surface can differ.
    pub surface: Surface,
    /// Exact prior component.
    pub before: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact proposed replacement component.
    pub after: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable mutation artifact. It is not an executable capability.
    pub operation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable expected-effect claim, not an observed result.
    pub expected_effect: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Distinct admitted source identities, in canonical ascending order.
    pub sources: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact externally required evaluations, in canonical ascending order.
    pub evaluations: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Exact rollback plan, without an observed restore or publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rollback {
    /// Immutable rollback artifact identity.
    pub identity: crate::patch::RollbackIdentity,
    /// Complete parent snapshot that must be restored.
    pub target: Snapshot,
    /// Required external rollback test identity, not its result.
    pub required_test: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Untrusted candidate artifact supplied for structural admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    /// Full candidate artifact identity, distinct from the compiler identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact immediate parent.
    pub parent: crate::patch::CompilerIdentity,
    /// Complete candidate compiler inventory.
    pub compiler: Compiler,
    /// Separate immutable candidate snapshot.
    pub snapshot: Snapshot,
    /// Root-to-parent compiler identities, excluding the candidate itself.
    pub lineage: alloc::vec::Vec<crate::patch::CompilerIdentity>,
    /// One declared replacement.
    pub mutation: Mutation,
    /// Bound rollback plan.
    pub rollback: Rollback,
}

/// External context. This must not be reconstructed from candidate claims.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Context {
    /// Authenticated immutable parent compiler.
    pub parent: Compiler,
    /// Authenticated complete parent snapshot.
    pub snapshot: Snapshot,
    /// Authenticated root-to-parent lineage, including the immediate parent.
    pub lineage: alloc::vec::Vec<crate::patch::CompilerIdentity>,
    /// Current admitted evidence identities, in canonical ascending order.
    pub sources: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Required evaluations that a candidate cannot weaken or replace.
    pub evaluations: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Required rollback test, retained outside candidate authority.
    pub rollback_test: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Structurally admitted, immutable proposal. It grants no execution authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate(pub(super) Draft);

impl Candidate {
    /// Read admitted bindings without changing the proposal.
    #[must_use]
    pub const fn bindings(&self) -> &Draft {
        &self.0
    }
}

/// Deterministic admission or access-policy failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A required content identity was the absent all-zero value.
    MissingIdentity,
    /// A bounded collection was empty or exceeded the contract ceiling.
    InvalidCount,
    /// References were duplicated or not in canonical ascending order.
    InvalidReferences,
    /// The external parent and its snapshot did not agree.
    InvalidContext,
    /// The candidate targets another parent.
    ParentMismatch,
    /// The candidate reused the active compiler or snapshot.
    InPlaceMutation,
    /// The complete inventory does not contain exactly the declared change.
    SurfaceMismatch,
    /// A source was not admitted by the external context.
    SourceNotAdmitted,
    /// Required evaluations or rollback test changed.
    EvaluationMismatch,
    /// The candidate changed immutable outer roots or the evidence epoch.
    OuterBoundaryChanged,
    /// Lineage was absent, cyclic, false, or inconsistent with the parent.
    LineageMismatch,
    /// The rollback target did not exactly match the parent snapshot.
    RollbackMismatch,
    /// The requested candidate access is outside this contract.
    AccessDenied,
    /// Replay input, output, or work bindings did not match.
    ReplayMismatch,
    /// An explicit resource ceiling was invalid or exceeded.
    BudgetExceeded,
    /// A frozen plan or its explicit random inputs were absent.
    InvalidPlan,
    /// Source branches overlap or do not describe two single-surface changes.
    MergeConflict,
}
