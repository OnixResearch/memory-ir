//! Content-bound memory policy and deterministic conflict state transitions.
//!
//! The core receives decoded policy, time, claims, evidence, authority, and
//! identities explicitly. It returns decisions and repository effect plans.
//! It performs no policy export, authentication, persistence, or publication.

mod contract;
mod decision;
mod evaluation;
mod issue;
mod model;
mod transition;

pub use contract::{
    ClaimEquivalence, ConflictGrouping, MemoryPolicy, PolicyDraft, ResolverCapability, SourceScope,
    SourceScopeRef, StableOrdering, SupportCount,
};
pub use decision::decide_conflict;
pub use issue::PolicyError;
pub use model::{
    AbstentionReason, AbstentionState, ActorFacts, ClaimFacts, ConflictDecision,
    ConflictEffectPlan, ConflictRequest, ConflictState, EvidenceFact, KeepOpenDecision,
    KeepOpenReason, OpenState, PlannedStatus, ReopenReason, ReopenedState, ResolutionState,
    TransitionPlan,
};
