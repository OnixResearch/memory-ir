/// Closed artifact payload families.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ArtifactFamily {
    /// Evidence observation, assertion, or execution record.
    Evidence,
    /// Structured state, action, and outcome episode.
    Episode,
    /// Unverified claim proposal.
    CandidateClaim,
    /// Claim linked to explicit verification evidence and policy.
    VerifiedClaim,
    /// Preserved disagreement between claims.
    Conflict,
    /// Candidate explanatory statement.
    Hypothesis,
    /// Conditional symbolic inference rule.
    SymbolicRule,
    /// Typed skill contract and test bindings.
    TypedSkill,
    /// Request to train an adapter from admitted evidence.
    TrainingRequest,
    /// Immutable set of training examples.
    TrainingSet,
    /// Manifest reference for a parameter or adapter patch.
    ParametricPatch,
    /// Compiled task memory image.
    TaskImage,
    /// Reference to transient activation state.
    Activation,
    /// Manifest reference for a learned latent memory store: persistent
    /// encodings of admitted sources, made by trained encoder and retriever
    /// weights and read through query-time rows by a frozen reader model. The
    /// rows are opaque to the IR.
    LatentEncoding,
}

/// Semantics of one evidence payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceRecordKind {
    /// Directly observed value.
    Observation,
    /// Source assertion without execution.
    Assertion,
    /// Shell-observed execution result.
    Execution,
}

/// Closed semantic role for a content-bound reference.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReferenceRole {
    /// Compiler contract or implementation input.
    Compiler,
    /// Policy input.
    Policy,
    /// Evidence input.
    Evidence,
    /// Immutable migration predecessor.
    Predecessor,
    /// Test or evaluation input.
    Test,
}

/// Bounded non-empty domain text.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DomainText(alloc::string::String);

impl DomainText {
    /// Validate and retain one domain string.
    pub fn parse(
        field: &'static str,
        value: impl Into<alloc::string::String>,
    ) -> Result<Self, super::error::PayloadError> {
        let value = value.into();
        if value.is_empty() || value.len() > 4_096 {
            return Err(super::error::PayloadError::InvalidText { field });
        }
        Ok(Self(value))
    }

    /// Return the validated text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Reference bound to a semantic role, expected family, and content identity.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ArtifactReference {
    role: ReferenceRole,
    expected_family: ArtifactFamily,
    content_identity: crate::types::ContentIdentity,
}

impl ArtifactReference {
    /// Create one explicit typed reference.
    #[must_use]
    pub const fn bind(
        role: ReferenceRole,
        expected_family: ArtifactFamily,
        content_identity: crate::types::ContentIdentity,
    ) -> Self {
        Self {
            role,
            expected_family,
            content_identity,
        }
    }

    /// Return the semantic reference role.
    #[must_use]
    pub const fn role(&self) -> ReferenceRole {
        self.role
    }

    /// Return the family required at resolution time.
    #[must_use]
    pub const fn expected_family(&self) -> ArtifactFamily {
        self.expected_family
    }

    /// Return the expected content identity.
    #[must_use]
    pub const fn content_identity(&self) -> crate::types::ContentIdentity {
        self.content_identity
    }
}

/// Observed resolution facts supplied by a shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReferenceObservation {
    /// Family observed after decoding canonical bytes.
    pub observed_family: ArtifactFamily,
    /// Content identity observed for canonical bytes.
    pub observed_identity: crate::types::ContentIdentity,
}

/// Validate observed resolution against a typed reference. A reference bound to
/// the all-zero absent identity names no bytes and resolves to nothing.
pub fn validate_reference_resolution(
    reference: &ArtifactReference,
    observation: ReferenceObservation,
) -> Result<(), super::error::PayloadError> {
    if super::invariants::is_zero(reference.content_identity) {
        return Err(super::error::PayloadError::MissingIdentity);
    }
    if reference.expected_family != observation.observed_family {
        return Err(super::error::PayloadError::ReferenceFamilyMismatch {
            expected: reference.expected_family,
            observed: observation.observed_family,
        });
    }
    if reference.content_identity != observation.observed_identity {
        return Err(super::error::PayloadError::ReferenceIdentityMismatch);
    }
    Ok(())
}
