#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure task-memory image linking over caller-supplied facts.
//!
//! The linker admits artifacts, closes dependencies, selects a bounded plan,
//! and derives non-canonical views. Repository reads, source authentication,
//! benchmark evaluation, receipts, and effects belong to callers.

extern crate alloc;

/// Deterministic image admission, dependency selection, and policy views.
pub mod image;
