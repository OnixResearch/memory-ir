#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure versioned repository transition, replay, rollback, and recovery policy.
//!
//! State, policy, time, and authority are caller-supplied. Durable transactions,
//! active-pointer publication, hashing, clocks, and receipts remain in shells.

extern crate alloc;

/// Deterministic repository transition and recovery decisions.
pub mod store;
