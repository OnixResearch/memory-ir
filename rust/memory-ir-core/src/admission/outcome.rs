/// Deterministic reason for rejecting an inbound item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rejection {
    /// A required content identity was the all-zero sentinel.
    MissingIdentity,
    /// The command and reviewed policy identities differ.
    PolicyIdentityMismatch,
    /// Policy bounds or time limits are invalid.
    InvalidPolicy,
    /// A bounded input collection exceeds policy, or a prior admission row
    /// carries an all-zero identity or repeats an admission or retry identity.
    InputLimitExceeded,
    /// Provenance contains a duplicate identity.
    DuplicateProvenance,
    /// Payload family or evidence kind does not match the declared role.
    PayloadRoleMismatch,
    /// A derived summary has no source evidence linkage, or its provenance
    /// names the summary's own content identity.
    MissingDerivedProvenance,
    /// Record or capture time is absent.
    MissingTime,
    /// Temporal facts are reversed, stale, or beyond permitted future skew.
    InvalidTime,
    /// The observed source class cannot make the declared input.
    SourceRoleMismatch,
    /// The source lacks an authentication observation.
    SourceUnauthenticated,
    /// Current authority cannot admit and persist this role.
    AuthorityDenied,
    /// Current authority is expired or temporally malformed.
    AuthorityExpired,
    /// One idempotency identity was reused for different input facts.
    ConflictingReplay,
    /// The same content and context were submitted under a new retry identity.
    DuplicateContent,
    /// Redaction linkage is absent, circular, or does not report information loss.
    InvalidRedaction,
}

/// Event returned by the core. It is data, not an observed effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    /// A new accepted persistence plan was created.
    Accepted,
    /// Equal content with distinct source, provenance, or time remains distinct.
    DuplicateContentDistinguished,
    /// The input was rejected before persistence.
    Rejected(Rejection),
    /// The raw input must remain outside retrieval.
    Quarantined,
    /// An exact prior observed result was selected without another effect.
    Replayed,
}

/// Sensitivity state carried into an accepted persistence plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AcceptedSensitivity {
    /// No restricted content was observed.
    Public,
    /// Redacted content with explicit source linkage and information loss.
    Redacted {
        /// Original content identity retained as lineage.
        source_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Redaction observation identity.
        redaction_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
}

/// Pure repository effect plan for one accepted input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidencePersistencePlan {
    /// Complete admission command identity.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Artifact identity to write.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Canonical content identity to write.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Validated payload to project through a shell adapter.
    pub payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    /// Declared role retained with the record.
    pub role: super::model::EvidenceInputRole,
    /// Source identity retained with the record.
    pub source_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Provenance identities retained with the record.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Complete provenance identity.
    pub provenance_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete temporal identity.
    pub temporal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Redaction state and linkage.
    pub sensitivity: AcceptedSensitivity,
    /// Retry-coalescing identity.
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected active repository parent.
    pub repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed admission policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External authority decision identity.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior equal-content artifact retained as an explicit relation: the
    /// smallest artifact identity among accepted prior rows with equal content
    /// and a different context, never the command's own artifact.
    pub duplicate_of: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
    /// Domain events emitted with the plan.
    pub events: alloc::vec::Vec<Event>,
}

impl EvidencePersistencePlan {
    /// Whether the record is immutable primary evidence rather than a model proposal.
    #[must_use]
    pub const fn is_primary_evidence(&self) -> bool {
        !matches!(self.role, super::model::EvidenceInputRole::DerivedSummary)
    }
}

/// Protection action to execute outside the core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuarantineAction {
    /// Store outside retrieval and request bounded redaction before re-admission.
    RedactAndReadmit,
    /// Store outside retrieval with no automatic publication path.
    QuarantineOnly,
}

/// Pure quarantine effect plan. It does not claim storage or redaction occurred.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuarantinePlan {
    /// Admission command identity.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Raw content identity that must not enter retrieval.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Source identity retained for lineage.
    pub source_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Required protection action.
    pub action: QuarantineAction,
    /// Domain event emitted with the plan.
    pub event: Event,
}

/// Rejected result with no protected effect plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RejectedEvidence {
    /// Complete admission command identity.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Deterministic rejection reason.
    pub reason: Rejection,
    /// Domain event returned by the core.
    pub event: Event,
}

/// Exact replay of one prior observed outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Replayed {
    /// Prior receipt identity.
    pub receipt_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior observed terminal outcome.
    pub outcome: super::model::PriorOutcome,
    /// Replay event. No effect is planned.
    pub event: Event,
}

/// Closed deterministic admission result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Persist this accepted plan through an authorized repository shell.
    Accept(alloc::boxed::Box<EvidencePersistencePlan>),
    /// Return a bounded rejection without a protected effect.
    Reject(RejectedEvidence),
    /// Execute this protection plan outside retrieval.
    Quarantine(QuarantinePlan),
    /// Return a prior observed outcome without another effect.
    Replay(Replayed),
}
