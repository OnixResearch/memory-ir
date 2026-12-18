#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Derived-state evaluation harness over the Memory IR cores.
//!
//! A [`fixture::Scenario`] is a small symbolic history: records, the derived
//! states computed from them, the dependency edges between both, and
//! checkpoints of events. [`gold::recompute`] derives every tracked query's
//! gold answer, derivation DAG, support, and minimal witnesses from the fixture
//! alone. [`evaluate`] replays the same history through Memory IR surfaces used
//! as black boxes (`plan_invalidation` for maintenance, `decide_conflict` for
//! conflict resolutions, and the epoch-bound query for every context, with its
//! provenance check only when questions gather along their derivation) and
//! scores answer reliability, failure diagnosis, and maintenance against that
//! gold.
//!
//! The harness is evaluation only. It admits no training, grants and checks no
//! authority, and claims no MemDerive score parity; the crate README states
//! these non-claims and the go/no-go note the measurements support.

extern crate alloc;

pub mod diagnosis;
mod error;
pub mod fixture;
pub mod gold;
mod history;
pub mod pack;
mod reader;
mod replay;
pub mod report;
mod rules;
mod surfaces;

pub use error::Error;
pub use report::evaluate;
