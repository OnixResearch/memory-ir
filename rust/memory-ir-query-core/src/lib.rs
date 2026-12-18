#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure epoch-bound repository query, paging, recall, and accelerator policy.
//!
//! The caller supplies the store-owned epoch, records, policy, time, and authority;
//! repository I/O, indexes, caching, hashing, and receipts remain in shells.

extern crate alloc;

/// Deterministic query planning, scanning, and accelerator conformance.
pub mod query;
