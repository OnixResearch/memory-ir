//! Explicit retention facts and reviewed policy bounds.
//!
//! Every field is a caller observation or a reviewed policy bound. No field
//! proves that an effect occurred or that an enumeration was complete.

/// Observed sensitivity class of one retained payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SensitivityClass {
    /// No restricted content was observed.
    Public,
    /// Reviewed policy restricts the payload without a detected credential.
    Restricted,
    /// A detector observed secret material in the payload.
    SecretDetected {
        /// Identity of the detector observation.
        detector: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
}

/// Reviewed retention purpose declared for one artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Purpose {
    /// Stable reviewed purpose label.
    pub label: alloc::string::String,
}

/// Declared expiry schedule for one artifact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Schedule {
    /// Exclusive expiry instant, or no scheduled expiry.
    pub expires_at: Option<i64>,
}

/// One active hold reported by the authority that imposed it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hold {
    /// Hold identity reported by the imposing authority.
    pub hold_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Declared basis label. This core draws no legal conclusion from it.
    pub basis: alloc::string::String,
}

/// Current dedicated authority observations for destructive operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Identity of the current external authority decision.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether payload purge is currently authorized.
    pub can_purge: bool,
    /// Whether hold release is currently authorized.
    pub can_release_hold: bool,
    /// Time at which the external decision was observed.
    pub observed_at: i64,
    /// Exclusive expiry of the external decision.
    pub valid_until: i64,
}

/// Requested retention scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope {
    /// Evaluate the complete artifact at every bound location.
    Whole,
    /// Evaluate only non-authoritative retrieval copies.
    CacheOnly,
}

/// Explicit request to release one active hold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HoldRelease {
    /// Hold to release.
    pub hold_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current dedicated authority for hold release.
    pub authority: AuthorityFacts,
}

/// Reviewed retention, deletion, and authorization bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Content identity of the reviewed policy.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether detected secret payloads require a bounded projection.
    pub requires_redaction: bool,
    /// Whether an expired artifact is withdrawn instead of purged.
    pub withdraw_on_expiry: bool,
    /// Whether policy permits proceeding with derivatives left unbuilt.
    pub allows_unresolved_remediation: bool,
    /// Maximum enumerated locations in one decision.
    pub max_locations: u16,
    /// Maximum enumerated dependents in one decision.
    pub max_dependents: u16,
    /// Maximum enumerated derivatives in one decision.
    pub max_derivatives: u16,
    /// Maximum active holds in one decision.
    pub max_holds: u16,
}

/// Complete transport-neutral input for one retention decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Artifact family.
    pub kind: neural_stream_memory_ir_contracts_core::ArtifactKind,
    /// Current publication status.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Caller-verified payload content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed sensitivity class.
    pub sensitivity: SensitivityClass,
    /// Declared retention purpose, when one exists.
    pub purpose: Option<Purpose>,
    /// Declared expiry schedule.
    pub schedule: Schedule,
    /// Current time, when observed. The core never reads a clock.
    pub current_time: Option<i64>,
    /// Active holds reported by the shell.
    pub holds: alloc::vec::Vec<Hold>,
    /// Requested hold release, when the caller asks for one.
    pub release: Option<HoldRelease>,
    /// Enumerated payload copy locations.
    pub locations: alloc::vec::Vec<super::locations::LocationInventory>,
    /// Independently observed completeness of the location enumeration.
    /// This is not inferred from the entries that happened to be supplied.
    pub inventory_complete: bool,
    /// Exact source and derivative payload identities whose locations must
    /// all be accounted for. The source identity must always be included.
    pub required_copies: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Dependent artifacts in the invalidation closure.
    pub dependents: alloc::vec::Vec<super::locations::Dependent>,
    /// Enumerated parametric derivatives.
    pub derivatives: alloc::vec::Vec<super::locations::Derivative>,
    /// Current dedicated authority for destructive operations.
    pub authority: Option<AuthorityFacts>,
    /// Reviewed retention policy.
    pub policy: Policy,
    /// Requested retention scope.
    pub scope: Scope,
    /// Sensitive lineage root retained in the tombstone, when known.
    pub lineage_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}
