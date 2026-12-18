//! Pure retention, withdrawal, redaction, and deletion-planning policy.
//!
//! The module receives sensitivity, purpose, schedule, hold, current-time,
//! location, derivative, dependency, authority, and policy facts explicitly.
//! It emits decisions and effect plans only. Clocks, hashing, adapter
//! observations, routing fences, rebuilds, payload deletion, and receipts
//! remain in shells. No decision here establishes legal compliance, lawful
//! basis, or successful deletion.

mod checks;
mod decision;
mod issue;
mod locations;
mod model;
mod plans;

pub use decision::decide;
pub use issue::Error;
pub use locations::{
    DeletionState, Dependent, DependentState, Derivative, DerivativeState, LocationClass,
    LocationInventory, Tombstone,
};
pub use model::{
    AuthorityFacts, Hold, HoldRelease, Policy, Purpose, Request, Schedule, Scope, SensitivityClass,
};
pub use plans::{
    ApprovedDependent, Decision, Denial, DependentAction, DerivativeDisposition, DerivativePlan,
    LocationAction, LocationPlan, PendingRemediation, ProjectionPlan, PurgePlan, WithdrawalPlan,
};
