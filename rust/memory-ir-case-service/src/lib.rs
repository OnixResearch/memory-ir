//! Source-bound, creator-issued synthetic task episodes over the same typed
//! neural-stream RepositoryPort and ReceiptPort used by the memory shell.
//! This package is AGPL and never linked into the MIT/Apache swarm runtime.

// The cores deny this; the case service also compiles `memory-ir-shell`'s query
// module by path, so the attribute covers that source too.
#![deny(missing_docs)]

#[path = "../../memory-ir-shell/src/query/mod.rs"]
pub mod query;
pub mod repository;
