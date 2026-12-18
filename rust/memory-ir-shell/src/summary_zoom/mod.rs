//! Application-owned epoch-bound query-to-image and derived-lineage boundaries.
//!
//! The query-to-image projection adds no active-pointer or model port.
//! Derived candidates use the existing admission, repository, and query ports
//! plus an application-owned fresh descendant-admission observation port;
//! their content never grants source or effect authority.

pub mod admission;
pub mod coverage;
#[path = "custody/mod.rs"]
pub mod custody;
mod flow;
pub mod generation;
#[path = "lineage/invalidation.rs"]
pub mod invalidation;
pub mod lineage;
pub mod retention;
#[path = "storage/mod.rs"]
pub mod storage;
/// Public-synthetic-only benchmark; final inference and offline scoring remain separate.
pub mod synthetic;
pub mod zoom;

pub use flow::{Error, Response, execute};
pub use lineage::{
    ByteRange, ContentObservation, ContentPort, SourceObservation, SourcePort, SourceSelection,
    admit, canonical_manifest, inspect, leaf_identity,
};
