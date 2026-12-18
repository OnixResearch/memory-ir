/// Declared semantic role of one inbound memory item.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EvidenceInputRole {
    /// Direct observation from an instrument.
    Observation,
    /// Statement by an authenticated principal.
    Assertion,
    /// Shell-observed execution result.
    Execution,
    /// Model-derived summary retained as a candidate claim.
    DerivedSummary,
}

/// Observed class of the external source.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SourceRole {
    /// Measurement instrument or observation adapter.
    Instrument,
    /// Authenticated asserting principal.
    Principal,
    /// Executor whose result was observed by the shell.
    Executor,
    /// Model that proposed a derived summary.
    Model,
}

/// Source and authentication observations supplied by an inbound shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceFacts {
    /// Stable identity of the observed source.
    pub source_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Source class observed by the adapter.
    pub role: SourceRole,
    /// Whether an external authenticator accepted the source.
    pub authenticated: bool,
    /// Exact authentication observation, when authentication succeeded.
    pub authentication_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Explicit temporal facts. The core never reads a clock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeFacts {
    /// World-valid interval supplied by the source.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// Source capture time, when observed.
    pub captured_at: Option<i64>,
    /// Shell-observed record time, when observed.
    pub recorded_at: Option<i64>,
    /// Content identity of all temporal source material.
    pub temporal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Sensitivity and redaction observations supplied to policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SensitivityFacts {
    /// No restricted content was detected.
    Public,
    /// Content is restricted by policy even when it has no detected credential.
    Restricted,
    /// Raw content contains a detected secret and cannot be published.
    SecretDetected {
        /// Identity of the detector observation.
        detector_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// Content is a lossy redacted replacement linked to its source.
    Redacted {
        /// Identity of the unredacted source content.
        source_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Identity of the redaction observation.
        redaction_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Whether information loss was explicitly observed.
        information_loss: bool,
    },
}

/// Current admission authority facts supplied by a shell adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Exact external authority decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Roles within the authority grant.
    pub allowed_roles: alloc::vec::Vec<EvidenceInputRole>,
    /// Whether admission is permitted.
    pub can_admit: bool,
    /// Whether repository persistence is permitted.
    pub can_persist: bool,
    /// Time at which the authority decision was observed.
    pub observed_at: i64,
    /// Exclusive expiry of the authority decision.
    pub valid_until: i64,
}

/// Prior observed outcome retained for exact admission replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PriorOutcome {
    /// The prior item was accepted and durably published.
    Accepted,
    /// The prior item was rejected before a protected effect.
    Rejected,
    /// The prior item was quarantined and not published. Its storage outside
    /// retrieval was not necessarily observed: a quarantine whose storage
    /// observation was refused is also recorded and replayed as quarantined,
    /// so that a retry does not quarantine again.
    Quarantined,
}

/// Explicit prior admission facts used for replay and duplicate decisions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PriorFacts {
    /// Identity of the complete prior admission command.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Retry-coalescing identity of the prior command.
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable artifact identity requested by the prior command.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Declared role of the prior command.
    pub role: EvidenceInputRole,
    /// Canonical content identity of the prior input.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Source identity of the prior input.
    pub source_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of complete provenance facts.
    pub provenance_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of complete temporal facts.
    pub temporal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Receipt that records the prior observed outcome.
    pub receipt_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior observed outcome.
    pub outcome: PriorOutcome,
}

/// Reviewed deterministic admission policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Content identity of the reviewed policy.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum provenance references in one command.
    pub max_provenance: u16,
    /// Maximum prior admission facts accepted in one decision.
    pub max_prior_admissions: u16,
    /// Maximum age between capture and record time.
    pub max_input_age_seconds: i64,
    /// Maximum permitted future skew for capture and valid time.
    pub max_future_skew_seconds: i64,
    /// Whether restricted content is quarantined.
    pub quarantine_restricted: bool,
    /// Whether explicitly linked redacted content can be admitted.
    pub allow_redacted: bool,
}

/// Complete transport-neutral command passed to the functional core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmitEvidenceCommand {
    /// Identity of the complete admission command.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable identity for the resulting artifact.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Retry-coalescing identity.
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Declared semantic input role.
    pub role: EvidenceInputRole,
    /// Family-validated payload.
    pub payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    /// Canonical payload content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Source and authentication observations.
    pub source: SourceFacts,
    /// Ordered provenance identities.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Identity of complete provenance material.
    pub provenance_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit temporal facts.
    pub time: TimeFacts,
    /// Sensitivity and redaction observations.
    pub sensitivity: SensitivityFacts,
    /// Current admission authority facts.
    pub authority: AuthorityFacts,
    /// Active repository parent observed before admission.
    pub repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Policy identity expected by the caller.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior outcomes used for replay and duplicate decisions.
    pub prior_admissions: alloc::vec::Vec<PriorFacts>,
}
