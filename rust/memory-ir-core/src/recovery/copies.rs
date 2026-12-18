//! Enumerated backup and replica copies for retention propagation.
//!
//! Every copy is enumerated explicitly. A copy with no observed outcome is
//! never treated as deleted, and it blocks a complete-deletion claim while the
//! decision names it. The copies supplied never prove that no other copy
//! exists, so a complete claim also needs the enumeration's completeness
//! observed independently.

/// Enumerated copy roles that retention policy must reach.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CopyRole {
    /// Backup or snapshot copy.
    Backup,
    /// Read-only replica copy.
    Replica,
}

/// Observed outcome reported for one in-scope copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CopyOutcome {
    /// The adapter observed the payload become unavailable.
    Purged,
    /// Active use was withdrawn while payload bytes remain.
    Withdrawn,
    /// An admitted schedule or hold retains the payload. A reported hold
    /// withholds a purge of the payload, as a declared one does.
    Retained {
        /// Retention class that retains the payload.
        retention: super::model::RetentionClass,
    },
    /// The adapter observed a failure. The payload may remain.
    Failed,
    /// The adapter could not determine the outcome. The payload may remain.
    Uncertain,
}

impl CopyOutcome {
    /// Return whether the outcome makes the payload unavailable at this copy.
    #[must_use]
    pub const fn is_payload_unavailable(&self) -> bool {
        matches!(self, Self::Purged)
    }
}

/// One enumerated copy in one retention scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CopyFacts {
    /// Enumerated copy identity.
    pub copy_identity: super::identities::CopyIdentity,
    /// Copy role.
    pub role: CopyRole,
    /// Retention class declared for this copy. A declared hold withholds a
    /// purge of the payload.
    pub retention: super::model::RetentionClass,
    /// Observed outcome, when the adapter reported one.
    pub outcome: Option<CopyOutcome>,
}

/// Requested propagation of one retention or deletion decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CopyOperation {
    /// Propagate a payload purge to every in-scope copy.
    Purge,
    /// Withdraw active use while payload bytes remain.
    Withdraw,
    /// Re-apply an admitted schedule or hold. A copy counts as retained only
    /// while the retention it reports still holds at the decision instant.
    EnforceRetention,
}

/// Complete explicit request for one retention-propagation decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PropagationRequest {
    /// Identity of the originating retained payload.
    pub payload_identity: super::identities::CopyIdentity,
    /// Reviewed policy identity that governs the copies.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Requested operation.
    pub operation: CopyOperation,
    /// Active hold reported by the imposing authority, when one exists.
    pub active_hold: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Enumerated in-scope copies.
    pub copies: alloc::vec::Vec<CopyFacts>,
    /// Independently observed completeness of the copy enumeration: whether
    /// the adapter that enumerated `copies` observed that they name every
    /// in-scope copy. It is never inferred from the copies that happened to
    /// be supplied, and a complete-deletion claim requires it.
    pub is_enumeration_complete: bool,
    /// Maximum enumerated copies admitted by policy.
    pub max_copies: u16,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}
