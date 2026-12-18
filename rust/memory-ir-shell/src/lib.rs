#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Shell-owned adapters for the typed Memory IR functional cores.
//!
//! This crate is outside the `no_std` contract and pilot cores. It translates transport
//! fixtures and typed artifacts. It also sequences repository effects and uses
//! pinned Kamacite, Animus, and Durable File Publication contracts. It grants
//! no host authority.

#[cfg(test)]
extern crate self as neural_stream_memory_ir_shell;

/// Pinned Choregraph projection and authority-bound protocol shell.
pub mod choreography;
/// Versioned repository application shell and outbound ports.
pub mod commit;
/// Nickel Export manifest and memory-policy consumer adapter.
pub mod configuration;
/// Bounded payload and migration evidence fixture.
pub mod conformance;
/// Runtime memory-coordination rendering, policy adapters, ports, and campaign.
pub mod coordinator;
/// Shared invalidation fixture adapter and direct controls.
pub mod fixture;
/// Task-memory image shell projection, compatibility, and benchmark.
pub mod image;
/// Evidence-input application operation and external-effect ports.
pub mod ingestion;
/// Pinned Kamacite canonical interchange adapter.
pub mod kamacite;
/// Ouro looped-model proposer adapter, generation port, and composition root.
pub mod looped;
/// Parametric adapter quiescence and current-authority shell boundary.
pub mod materialization;
/// Deployment composition root, operations ports, fake adapters, drills, and campaign.
pub mod operations;
/// Learned-memory proposer, validation, evaluation, and promotion shell.
pub mod patch;
/// Integrated memory-compiler pilot composition root, shared host, and campaign.
pub mod pilot;
/// Epoch-bound repository query, recall, acceleration, and receipt shell.
pub mod query;
/// Backup, restore, replica, fencing, failover, and copy-retention shell.
pub mod recovery;
/// Deletion, hold, and derivative remediation application shell.
pub mod retention;
/// Frozen data-only compiler-successor experiment and evidence adapter.
pub mod successor;
/// Epoch-bound application operation using owned query ports and pure task-image admission.
pub mod summary_zoom;
