#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure content-bound memory policy and deterministic conflict transitions.
//!
//! The caller supplies decoded policy, claims, time, identities, and authority.
//! The core plans transitions only; policy export, authentication, persistence,
//! publication, effect execution, and receipts remain with the caller's shell.

extern crate alloc;

/// Content-bound conflict and reopening policy over caller-supplied facts.
pub mod resolution;
