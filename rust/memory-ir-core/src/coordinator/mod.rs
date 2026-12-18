//! Pure runtime memory-coordination views, action protocol, and admission.
//!
//! Callers supply views, task state, history, protocol, time, policy,
//! authority facts, and integer budgets explicitly. Rendering, model calls,
//! retrieval, note persistence, clocks, hashing, and receipts remain in
//! shells. Nothing here writes memory, publishes an epoch, promotes a policy,
//! or grants effect authority: every model action stays a typed proposal until
//! deterministic admission succeeds.

mod activation;
mod evaluation;
mod gate;
mod projection;
mod rollout;
mod vocabulary;

pub use activation::{
    cohort_use, is_recurrent_bound, route_trained, Architecture, CohortUse, InactiveReason,
    RecurrentBinding, Route, RouteFacts, SourceAdmission, TrainedCandidate,
};
pub use evaluation::{
    assess_progress, classify_necessity, recurrent_cost, select_arm, tally_actions, ActionTally,
    ArmKind, ArmResult, Comparison, Cost, CostScope, Ineligibility, IneligibleArm, MatchedContract,
    Measurement, MeasurementSource, MemoryState, NecessityObservation, NecessityVerdict,
    ProgressDeclaration, ProgressRejection, ProgressSignal, ProgressVerdict, RankedArm,
    RecurrentCost, Selection, SelectionProtocol, ARM_KINDS,
};
pub use gate::{
    admit_action, is_available, AccessCosts, ActionPlan, AdmissionPolicy, AdmissionRequest,
    AuthorityFacts, Denial, HistoryEntry, TaskFacts,
};
pub use projection::{
    project_views, standing, BeliefClaim, BeliefEntry, ExclusionReason, PolicyViews, Standing,
    ViewBounds, ViewExclusion, ViewKind, ViewSource,
};
pub use rollout::{
    buffer_note, check_read, close_batch, open_batch, ClosedBatch, EpochError, EpochFence,
    EpochObservation, NoteBuffer,
};
pub use vocabulary::{
    decode_action, is_protocol_valid, ActionDraft, ActionKind, DecodeError, OperationBindings,
    Proposal, Protocol, ACTION_KINDS, INSPECT_BELIEF, PROPOSE_MEMORY_NOTE, PROPOSE_PROGRESS_UPDATE,
    RECALL_EXPERIENCE,
};

/// Maximum items in any one policy-facing view.
pub const MAX_VIEW_ITEMS: u16 = 64;
/// Maximum untrusted notes buffered in one rollout batch.
pub const MAX_BUFFERED_NOTES: u16 = 128;

/// Deterministic coordinator input rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A required identity is absent.
    MissingIdentity,
    /// A view bound exceeds its maximum.
    InvalidBounds,
    /// The view source claims canonical or authority status.
    CanonicalSource,
    /// The five matched arms are not each present exactly once.
    IncompleteArms,
    /// Terminal selection is not frozen separately from exploration priority.
    SelectorNotFrozen,
    /// A cost total overflowed.
    CostOverflow,
    /// An item count overflowed its bounded integer.
    ItemOverflow,
    /// An image item sits in a view its use class does not select: an
    /// Experience item among Belief items, or another use class among
    /// Experience items.
    MisplacedItem,
    /// A Progress identity is listed more than once.
    DuplicateProgress,
    /// An image item lists one provenance identity more than once.
    DuplicateProvenance,
    /// Two Belief claims for one content identity carry different facts.
    ConflictingClaim,
}
