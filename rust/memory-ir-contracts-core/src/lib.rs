#![no_std]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

//! Pure typed Memory IR artifact envelopes and payload contracts.
//!
//! Callers supply identities, temporal facts, payloads, and authority facts.
//! Canonical encoding, hashing, persistence, and protected effects belong to
//! application-owned shells; this crate only validates and plans domain data.

extern crate alloc;

/// Family-specific Memory IR payload contracts and migration policy.
pub mod contracts;
mod model;
mod rejection;
mod types;

pub use model::{
    ArtifactKind, ArtifactStatus, Authority, BitemporalFacts, EpistemicModality, MemoryArtifact,
    Relationships, ValidTime,
};
pub use rejection::DomainError;
pub use types::{
    ArtifactId, Confidence, ContentIdentity, ItemCount, Salience, ScorePpm, Sensitivity,
};

/// The artifact schema generation owned by this typed core.
pub const MEMORY_IR_SCHEMA_VERSION: u16 = 2;

/// Fixed-point denominator for confidence and salience values.
pub const SCORE_SCALE: u32 = 1_000_000;
