//! Fail-closed, effect-free exposure and derivation decisions over observed facts.
//!
//! The shell, not a candidate manifest or model, supplies independent recorded
//! and current observations. Exact denials are audit-only; `Visibility` cannot
//! reveal which target, or how many targets, were denied.

mod decision;
pub use decision::{decide, decide_source};

/// Unknown is never permission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Permission {
    /// No reviewed decision exists.
    Unknown,
    /// The reviewed decision refuses the operation.
    Denied,
    /// The reviewed decision permits the operation.
    Allowed,
}

/// Current withdrawal is a visibility decision, not evidence of physical purge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Retention {
    /// Available under the reviewed retention decision.
    Retained,
    /// Removed from active use while bytes may remain.
    Withdrawn,
    /// Only a redacted projection is available.
    Redacted,
    /// Payload deletion has been observed.
    Purged,
    /// Retention state is unavailable.
    Unknown,
}

/// An open, abstained or reopened conflict cannot be summarized as settled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Conflict {
    /// No incompatible claims apply.
    None,
    /// Independently admitted scoped resolution, never model-inferred.
    Resolved {
        /// Exact conflict identity.
        conflict: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Exact accepted resolution artifact identity.
        resolution: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// Incompatible claims still require separate handling.
    Unresolved {
        /// Exact unresolved conflict identity, retained in restricted audit.
        conflict: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// Conflict policy has not supplied a decision.
    Unknown,
}

/// Facts obtained from one authoritative epoch-recorded or current observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Facts {
    /// Observed exact content identity, not a manifest assertion.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Principal for whom this decision was observed.
    pub principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed authority decision identity.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact reviewed policy used for this observation.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fresh decision observation time.
    pub observed_at: i64,
    /// Exclusive authority expiration.
    pub authority_until: i64,
    /// Whether this principal can read or derive the target.
    pub authorized: bool,
    /// Highest sensitivity of this target as observed by policy.
    pub sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Every exact scope in which this target may be used.
    pub scopes: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    /// Admitted source-use permission for derived creation.
    pub derive_use: Permission,
    /// Admitted purpose for derived creation.
    pub derive_purpose: Permission,
    /// Admitted source-use permission for exposure.
    pub expose_use: Permission,
    /// Admitted purpose for exposure.
    pub expose_purpose: Permission,
    /// Retention permission at this observation.
    pub retention: Retention,
    /// World-valid interval.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// First recorded instant of the bound artifact, or of the separately
    /// identified prospective-node policy decision (not persistence).
    pub recorded_at: i64,
    /// Exclusive end of this recorded version, if known.
    pub record_until: Option<i64>,
    /// Lifecycle status at this observation.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Whether all dependencies are valid at this observation.
    pub dependencies_valid: bool,
    /// Current policy's conflict admission.
    pub conflict: Conflict,
}

/// Both observations of one exact node or descendant, in manifest order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    /// Exact node/descendant identity, never placed in a principal response.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// True only for the candidate summary node; sources must be active.
    pub is_node: bool,
    /// Authoritative as-of record time of this exact node/source epoch.
    pub record_time: i64,
    /// Independently reviewed use/purpose/retention policy for the epoch fact.
    pub recorded_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently reviewed policy effective at this current read.
    pub current_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observation of the bound historical source/node epoch.
    pub recorded: Facts,
    /// Independently obtained observation at the current read.
    pub current: Facts,
}

/// Explicit principal request. `record_time` is the historical cutoff;
/// `now` is the independently supplied current authority/retention time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Authenticated principal identity; the all-zero identity is refused.
    pub principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Requested exact scope.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Principal's current sensitivity ceiling.
    pub ceiling: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// World-valid time of the request.
    pub valid_at: i64,
    /// Historical record-time cutoff.
    pub record_time: i64,
    /// Explicit fresh read time.
    pub now: i64,
}

/// Exact audit reason. This type and its target identities MUST remain in a
/// restricted audit channel, not a principal-visible result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    /// An independent observation or reviewed policy fact could not be obtained.
    ObservationUnavailable,
    /// Missing, stale, revoked, or principal-mismatched authority, including an
    /// absent (all-zero) request principal.
    Authority,
    /// The requested node or descendant identity is absent (all zero), or the
    /// observed identity differs from it.
    Identity,
    /// An observation is not bound to the relevant reviewed policy.
    Policy,
    /// Sensitivity exceeds the principal's ceiling.
    Sensitivity,
    /// Scope is not admitted by both decisions.
    Scope,
    /// Use or purpose is denied or unknown.
    UseOrPurpose,
    /// Current or historical retention restricts content.
    Retention,
    /// World-valid or record-time interval is inapplicable.
    Time,
    /// Record is not active (or the candidate node is not a candidate).
    Status,
    /// An invalid dependency blocks use.
    Dependency,
    /// Open, abstained, reopened, or unknown conflict blocks synthesis/exposure.
    Conflict,
}

/// Exact denial for one node or descendant; restricted audit only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Exclusion {
    /// Exact identity (not a principal handle).
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// First deterministic reason in recorded-then-current order.
    pub reason: Reason,
}

/// Coarse request-level result, identical for missing and restricted content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Visibility {
    /// Every node and descendant is readable for this operation.
    Available,
    /// No count, identity, position, or reason is revealed.
    Unavailable,
}

/// Audit-only decision; callers MUST project `visibility` alone to principals.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decision {
    /// Coarse principal-facing result.
    pub visibility: Visibility,
    /// Restricted audit denials, in supplied node/descendant order.
    pub exclusions: alloc::vec::Vec<Exclusion>,
    /// Most restrictive sensitivity across all checked observations.
    pub effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
}
