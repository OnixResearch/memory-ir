/// Domain artifact family.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ArtifactKind {
    /// Immutable record of an observation, assertion, command, or execution.
    Evidence,
    /// Structured state/action/outcome record.
    Episode,
    /// Scoped semantic proposition.
    Claim,
    /// Unverified proposition kept outside authoritative use.
    Hypothesis,
    /// Conditional inference artifact.
    Rule,
    /// Typed executable procedure.
    Skill,
    /// Evidence-derived parameter or adapter materialization.
    ParametricPatch,
    /// Precomputed transient neural state.
    ActivationImage,
    /// Extension kind whose meaning is owned by a versioned external contract.
    Other(alloc::string::String),
}

impl ArtifactKind {
    pub(crate) fn validate_kind(&self) -> Result<(), crate::rejection::DomainError> {
        if let Self::Other(value) = self {
            require_non_empty(RequiredText {
                field: "artifact_kind",
                value,
            })?;
        }
        Ok(())
    }
}

/// Epistemic status of the payload, distinct from publication status.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EpistemicModality {
    /// Directly observed by an admitted instrument or principal.
    Observed,
    /// Asserted by a source without independent verification.
    Asserted,
    /// Derived by an identified inference procedure.
    Inferred,
    /// Proposed but not yet verified.
    Hypothesized,
    /// Forecast about a future state.
    Predicted,
    /// Requested action or instruction.
    Commanded,
    /// Passed its declared verification procedure.
    Verified,
}

/// Publication and lifecycle status of an artifact.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ArtifactStatus {
    /// Proposed but not published for authoritative use.
    Candidate,
    /// Published and eligible within its scope.
    Active,
    /// Rejected by validation or later evidence.
    Invalid,
    /// Source was explicitly withdrawn.
    Retracted,
    /// A later scoped artifact replaced it.
    Superseded,
    /// A dependency changed and the artifact requires review.
    Tainted,
    /// Execution or loading is blocked pending review.
    Disabled,
}

/// Half-open world-validity interval using caller-owned integer time facts.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ValidTime {
    /// Inclusive beginning, or no known beginning.
    pub from: Option<i64>,
    /// Exclusive end, or no known end.
    pub until: Option<i64>,
}

impl ValidTime {
    /// Validate that the interval does not run backward.
    pub const fn validate_valid_time(self) -> Result<(), crate::rejection::DomainError> {
        if let (Some(from), Some(until)) = (self.from, self.until) {
            if until < from {
                return Err(crate::rejection::DomainError::InvalidValidTime { from, until });
            }
        }
        Ok(())
    }
}

/// Bitemporal facts: world validity and the caller-observed record time.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BitemporalFacts {
    /// When the payload is asserted to be valid in the world.
    pub valid_time: ValidTime,
    /// When the shell recorded the artifact.
    pub recorded_at: i64,
}

/// Source entitlement, separate from confidence and salience.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Authority {
    /// Principal or authority owner identity.
    pub owner: alloc::string::String,
    /// Scope in which that owner may make the represented assertion.
    pub scope: alloc::string::String,
}

impl Authority {
    /// Validate authority identity and scope.
    pub fn validate_authority(&self) -> Result<(), crate::rejection::DomainError> {
        require_non_empty(RequiredText {
            field: "authority.owner",
            value: &self.owner,
        })?;
        require_non_empty(RequiredText {
            field: "authority.scope",
            value: &self.scope,
        })
    }
}

/// Explicit artifact relationships.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Relationships {
    /// Inputs from which this artifact was derived.
    pub derived_from: alloc::vec::Vec<crate::types::ArtifactId>,
    /// Artifacts for which this artifact provides support.
    pub supports: alloc::vec::Vec<crate::types::ArtifactId>,
    /// Artifacts contradicted by this artifact.
    pub contradicts: alloc::vec::Vec<crate::types::ArtifactId>,
    /// Older scoped artifacts replaced by this artifact.
    pub supersedes: alloc::vec::Vec<crate::types::ArtifactId>,
}

impl Relationships {
    /// Validate duplicate and self-reference invariants.
    pub fn validate_relationships(
        &self,
        owner: &crate::types::ArtifactId,
    ) -> Result<(), crate::rejection::DomainError> {
        validate_relation("derived_from", owner, &self.derived_from)?;
        validate_relation("supports", owner, &self.supports)?;
        validate_relation("contradicts", owner, &self.contradicts)?;
        validate_relation("supersedes", owner, &self.supersedes)
    }
}

/// Canonical typed Memory IR artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryArtifact<P> {
    /// Artifact schema generation.
    pub schema_version: u16,
    /// Stable artifact identity.
    pub id: crate::types::ArtifactId,
    /// Artifact family.
    pub kind: ArtifactKind,
    /// Domain payload whose type is owned by the artifact family.
    pub payload: P,
    /// Epistemic meaning of the payload.
    pub modality: EpistemicModality,
    /// Source authority facts.
    pub authority: Authority,
    /// Estimated correctness, separate from authority and salience.
    pub confidence: crate::types::Confidence,
    /// Current usefulness, separate from authority and confidence.
    pub salience: crate::types::Salience,
    /// World-valid and record-time facts.
    pub time: BitemporalFacts,
    /// Explicit dependency and conflict relations.
    pub relationships: Relationships,
    /// Publication lifecycle state.
    pub status: ArtifactStatus,
    /// Exact compiler contract identity.
    pub compiler_version: alloc::string::String,
    /// Exact policy contract identity.
    pub policy_version: alloc::string::String,
    /// Caller-verified content identity. The all-zero digest states that no
    /// bytes are bound and is rejected by [`MemoryArtifact::validate`].
    pub content_identity: crate::types::ContentIdentity,
}

impl<P> MemoryArtifact<P> {
    /// Validate the artifact envelope without inspecting its payload.
    pub fn validate(&self) -> Result<(), crate::rejection::DomainError> {
        if self.schema_version != crate::MEMORY_IR_SCHEMA_VERSION {
            return Err(crate::rejection::DomainError::UnsupportedSchema {
                expected: crate::MEMORY_IR_SCHEMA_VERSION,
                observed: self.schema_version,
            });
        }
        if self.content_identity.digest_bytes() == [0; 32] {
            return Err(crate::rejection::DomainError::MissingContentIdentity);
        }
        self.kind.validate_kind()?;
        self.authority.validate_authority()?;
        self.time.valid_time.validate_valid_time()?;
        self.relationships.validate_relationships(&self.id)?;
        require_non_empty(RequiredText {
            field: "compiler_version",
            value: &self.compiler_version,
        })?;
        require_non_empty(RequiredText {
            field: "policy_version",
            value: &self.policy_version,
        })
    }
}

struct RequiredText<'a> {
    field: &'static str,
    value: &'a str,
}

fn require_non_empty(input: RequiredText<'_>) -> Result<(), crate::rejection::DomainError> {
    if input.value.is_empty() {
        return Err(crate::rejection::DomainError::EmptyField(input.field));
    }
    Ok(())
}

fn validate_relation(
    relation: &'static str,
    owner: &crate::types::ArtifactId,
    values: &[crate::types::ArtifactId],
) -> Result<(), crate::rejection::DomainError> {
    let mut seen = alloc::collections::BTreeSet::new();
    for value in values {
        if value == owner {
            return Err(crate::rejection::DomainError::SelfReference {
                relation,
                artifact_id: value.clone(),
            });
        }
        if !seen.insert(value.clone()) {
            return Err(crate::rejection::DomainError::DuplicateRelation {
                relation,
                artifact_id: value.clone(),
            });
        }
    }
    Ok(())
}
