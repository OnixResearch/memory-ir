//! Pure deterministic task-memory linker and policy-facing view derivation.
//!
//! The linker receives all task, state, principal, time, authority, candidate,
//! dependency, policy, and integer-budget facts explicitly. It performs no
//! retrieval, rendering, provider, persistence, model, or effect operation.

mod checks;
mod dependency;
mod issue;
mod model;
mod planning;
mod views;

pub use issue::Error;
pub use model::{
    AuthorityFacts, Budget, Candidate, ConflictState, Exclusion, ExclusionReason, Plan, Policy,
    ProgressItem, Request, Selected, TaskState, Use, Views,
};
pub use planning::plan;
