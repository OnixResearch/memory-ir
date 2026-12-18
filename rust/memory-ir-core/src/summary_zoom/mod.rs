//! Explicit read-time boundary between the accepted query and task-image planners.
//!
//! This boundary does not construct summaries or grant source, model, or effect
//! authority. A caller-supplied page binding alone does not prove an authentic
//! repository scan; the application shell must obtain the page through its
//! authoritative query operation and record the observed query receipt.

pub mod admission;
pub mod coverage;
pub mod evaluation;
pub mod generation;
#[path = "coverage/invalidation.rs"]
pub mod invalidation;
mod lineage;
mod model;
mod planning;
#[path = "storage/mod.rs"]
pub mod storage;

pub use coverage::zoom;
pub use lineage::{
    validate, validate_structure, validate_subset, Candidate, Failure, ProposedRole, RawLeaf,
    SubsetAuthority,
};
pub use model::{Error, Plan, Prepared, Request};
pub use planning::{complete, prepare};
