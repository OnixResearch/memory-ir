//! Immutable, proposal-only compiler successor admission.
//!
//! The caller authenticates outer context and binds identities to actual bytes.
//! Structural admission is not code execution, sandboxing, or promotion.

mod admission;
mod boundary;
mod model;
/// Frozen bounded data-only compiler evaluation and search policy.
pub mod study;
mod validation;

pub use admission::admit;
pub use boundary::{check_access, Access, Resource, TrustRoot, TrustRoots};
pub use model::{
    Candidate, Compiler, Context, Draft, Error, Mutation, Rollback, Snapshot, Surface,
};

/// Maximum retained ancestor identities, including the immediate parent.
pub const MAX_ANCESTORS: usize = 8;
/// Maximum references in each source or evaluation collection.
pub const MAX_REFERENCES: usize = 32;
