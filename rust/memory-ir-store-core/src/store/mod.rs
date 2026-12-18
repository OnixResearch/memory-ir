//! Deterministic repository transition, replay, rollback, and recovery policy.
//!
//! This module consumes only explicit in-memory domain facts. It returns typed
//! plans and decisions. Storage transactions, active-pointer publication,
//! clocks, authority lookup, receipts, and all other effects remain in shells.

mod decision;
mod identities;
mod issue;
mod resume;
mod snapshot;
mod transition;

pub use decision::decide_transaction;
pub use identities::{EpochIdentity, IdempotencyIdentity, RequestIdentity, TransactionIdentity};
pub use issue::TransitionError;
pub use resume::{decide_recovery, RecoveryDecision, RecoveryRequest};
pub use snapshot::{ArtifactRecord, Epoch, ObservedPhase, PriorOutcome, RepositoryState};
pub use transition::{
    AuthorityFacts, EdgeChange, EdgeMutation, EventChange, EventKind, PublicationRequest,
    RepositoryPolicy, StatusChange, TransactionDecision, TransactionMode, TransactionPlan,
    TransactionRequest,
};
