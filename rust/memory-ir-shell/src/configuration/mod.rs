//! Deterministic Nickel Export manifest and memory-policy consumer adapter.
//!
//! Nickel owns reviewed human input and deterministic export. This adapter
//! validates exact export metadata and output identity, maps transport values,
//! and asks the Rust functional core to revalidate every domain invariant.

mod adapter;
/// Deterministic conflict-policy conformance fixture.
pub mod fixture;
mod issue;
mod schema;

pub use adapter::{LoadedPolicy, load_reviewed_policy};
pub use issue::PolicyLoadError;
