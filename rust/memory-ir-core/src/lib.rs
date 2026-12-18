#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Typed, deterministic Memory IR research-pilot policy.
//!
//! This crate is an alloc-only functional core over the independent Memory IR
//! envelope, payload, invalidation-planner, store, query, and image cores. Callers supply all
//! identities, time facts, and payloads explicitly. Filesystem,
//! JSON, hashing, clocks, model calls, persistence, authority verification,
//! effect execution, receipts, and promotion belong to shells and adapters.

extern crate alloc;

/// Pure admission policy for external memory evidence inputs.
pub mod admission;
/// Pure authority-bound protocol session and recovery policy.
pub mod choreography;
/// Pure runtime memory-coordination views, action protocol, admission, and evaluation.
pub mod coordinator;
/// Pure learned latent memory store manifests, re-encode plans, and read routing.
pub mod latent;
/// Pure external looped-model source, work, escalation, and decision policy.
pub mod looped;
/// Pure candidate manifests and ordered parameter-derivative remediation plans.
pub mod materialization;
/// Pure preregistered matched task-memory benefit evaluation and its separate latent arm.
pub mod memory_benefit;
/// Pure deployment composition, identity, authority, rollout, observation, and incident policy.
pub mod operations;
/// Pure learned-memory proposal, corpus, evaluation, and promotion policy.
pub mod patch;
/// Pure integrated memory-compiler pilot composition, chain, authority, recovery, and arms.
pub mod pilot;
/// Pure backup, restore, replica, fencing, failover, and copy-retention policy.
pub mod recovery;
/// Pure sensitivity, hold, expiry, deletion, and derivative remediation policy.
pub mod retention;
/// Pure immutable compiler-successor admission and candidate-view policy.
pub mod successor;
/// Pure epoch-bound query-to-task-image projection boundary.
pub mod summary_zoom;
