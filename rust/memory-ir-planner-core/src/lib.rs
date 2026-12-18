#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure, deterministic Memory IR dependency-graph invalidation planning.
//!
//! Callers supply graph identities and edges. Planning returns an ordered
//! dry-run closure; execution, authority, persistence, and receipts belong
//! to application-owned shells.

extern crate alloc;

mod early_cutoff;
mod graph;
mod planning;
mod records;

pub use early_cutoff::{
    EarlyCutoffPartitionStatus, EarlyCutoffPlan, PartitionCutoffDecision, PartitionFactDigest,
    plan_fact_set_early_cutoff,
};
pub use graph::{
    DependencyEdge, EdgeProvenance, InvalidationOutcome, InvalidationPlan, InvalidationStep,
    InvalidationTrigger, RelationKind,
};
pub use planning::plan_invalidation;
pub use records::GraphError;
