/// Untrusted family payload input before invariant checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayloadDraft {
    /// Explicit family schema generation.
    pub schema_version: u16,
    /// Primary family-owned domain content.
    pub content: super::model::DomainText,
    /// Named rule inputs or other bounded secondary values.
    pub inputs: alloc::vec::Vec<super::model::DomainText>,
    /// Content-bound compiler, policy, evidence, predecessor, or test references.
    pub references: alloc::vec::Vec<super::model::ArtifactReference>,
    /// Evidence semantics, present only for evidence records.
    pub evidence_kind: Option<super::model::EvidenceRecordKind>,
    /// Manifest or materialized-view identity when the family requires one.
    pub attachment_identity: Option<crate::types::ContentIdentity>,
}

/// Validated evidence payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidencePayload(pub(super) super::invariants::PayloadRecord);
/// Validated episode payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EpisodePayload(pub(super) super::invariants::PayloadRecord);
/// Validated candidate claim payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateClaimPayload(pub(super) super::invariants::PayloadRecord);
/// Validated verified claim payload, distinct from a candidate claim.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedClaimPayload(pub(super) super::invariants::PayloadRecord);
/// Validated preserved conflict payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictPayload(pub(super) super::invariants::PayloadRecord);
/// Validated hypothesis payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HypothesisPayload(pub(super) super::invariants::PayloadRecord);
/// Validated symbolic rule payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SymbolicRulePayload(pub(super) super::invariants::PayloadRecord);
/// Validated typed skill payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedSkillPayload(pub(super) super::invariants::PayloadRecord);
/// Validated adapter training request payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrainingRequestPayload(pub(super) super::invariants::PayloadRecord);
/// Validated immutable training set payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrainingSetPayload(pub(super) super::invariants::PayloadRecord);
/// Validated parametric patch manifest payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParametricPatchPayload(pub(super) super::invariants::PayloadRecord);
/// Validated compiled task image payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskImagePayload(pub(super) super::invariants::PayloadRecord);
/// Validated activation reference payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActivationPayload(pub(super) super::invariants::PayloadRecord);
/// Validated learned latent memory store manifest payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LatentEncodingPayload(pub(super) super::invariants::PayloadRecord);

/// Closed sum of all validated payload families.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MemoryPayload {
    /// Evidence record.
    Evidence(EvidencePayload),
    /// Episode.
    Episode(EpisodePayload),
    /// Candidate claim.
    CandidateClaim(CandidateClaimPayload),
    /// Verified claim.
    VerifiedClaim(VerifiedClaimPayload),
    /// Preserved conflict.
    Conflict(ConflictPayload),
    /// Hypothesis.
    Hypothesis(HypothesisPayload),
    /// Symbolic rule.
    SymbolicRule(SymbolicRulePayload),
    /// Typed skill.
    TypedSkill(TypedSkillPayload),
    /// Adapter training request.
    TrainingRequest(TrainingRequestPayload),
    /// Immutable training set.
    TrainingSet(TrainingSetPayload),
    /// Parametric patch manifest.
    ParametricPatch(ParametricPatchPayload),
    /// Compiled task image.
    TaskImage(TaskImagePayload),
    /// Activation reference.
    Activation(ActivationPayload),
    /// Learned latent memory store manifest.
    LatentEncoding(LatentEncodingPayload),
}

impl MemoryPayload {
    /// Return this payload's exact family.
    #[must_use]
    pub const fn family(&self) -> super::model::ArtifactFamily {
        self.record().family
    }

    /// Return this payload's schema generation.
    #[must_use]
    pub const fn schema_version(&self) -> u16 {
        self.record().schema_version
    }

    /// Return primary domain content.
    #[must_use]
    pub const fn content(&self) -> &super::model::DomainText {
        &self.record().content
    }

    /// Return bounded secondary values.
    #[must_use]
    pub fn inputs(&self) -> &[super::model::DomainText] {
        self.record().inputs.as_slice()
    }

    /// Return all typed content-bound references.
    #[must_use]
    pub fn references(&self) -> &[super::model::ArtifactReference] {
        self.record().references.as_slice()
    }

    /// Return evidence semantics when this is an evidence payload.
    #[must_use]
    pub const fn evidence_kind(&self) -> Option<super::model::EvidenceRecordKind> {
        self.record().evidence_kind
    }

    /// Return a manifest or materialized-view identity when present.
    #[must_use]
    pub const fn attachment_identity(&self) -> Option<crate::types::ContentIdentity> {
        self.record().attachment_identity
    }

    const fn record(&self) -> &super::invariants::PayloadRecord {
        match self {
            Self::Evidence(value) => &value.0,
            Self::Episode(value) => &value.0,
            Self::CandidateClaim(value) => &value.0,
            Self::VerifiedClaim(value) => &value.0,
            Self::Conflict(value) => &value.0,
            Self::Hypothesis(value) => &value.0,
            Self::SymbolicRule(value) => &value.0,
            Self::TypedSkill(value) => &value.0,
            Self::TrainingRequest(value) => &value.0,
            Self::TrainingSet(value) => &value.0,
            Self::ParametricPatch(value) => &value.0,
            Self::TaskImage(value) => &value.0,
            Self::Activation(value) => &value.0,
            Self::LatentEncoding(value) => &value.0,
        }
    }
}

/// Admit an evidence payload.
pub fn admit_evidence(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::Evidence, draft)
        .map(EvidencePayload)
        .map(MemoryPayload::Evidence)
}

/// Admit an episode payload.
pub fn admit_episode(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::Episode, draft)
        .map(EpisodePayload)
        .map(MemoryPayload::Episode)
}

/// Admit a candidate claim payload.
pub fn admit_candidate_claim(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::CandidateClaim, draft)
        .map(CandidateClaimPayload)
        .map(MemoryPayload::CandidateClaim)
}

/// Admit a verified claim payload.
pub fn admit_verified_claim(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::VerifiedClaim, draft)
        .map(VerifiedClaimPayload)
        .map(MemoryPayload::VerifiedClaim)
}

/// Admit a preserved conflict payload.
pub fn admit_conflict(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::Conflict, draft)
        .map(ConflictPayload)
        .map(MemoryPayload::Conflict)
}

/// Admit a hypothesis payload.
pub fn admit_hypothesis(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::Hypothesis, draft)
        .map(HypothesisPayload)
        .map(MemoryPayload::Hypothesis)
}

/// Admit a symbolic rule payload.
pub fn admit_symbolic_rule(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::SymbolicRule, draft)
        .map(SymbolicRulePayload)
        .map(MemoryPayload::SymbolicRule)
}

/// Admit a typed skill payload.
pub fn admit_typed_skill(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::TypedSkill, draft)
        .map(TypedSkillPayload)
        .map(MemoryPayload::TypedSkill)
}

/// Admit an adapter training request payload.
pub fn admit_training_request(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::TrainingRequest, draft)
        .map(TrainingRequestPayload)
        .map(MemoryPayload::TrainingRequest)
}

/// Admit an immutable training set payload.
pub fn admit_training_set(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::TrainingSet, draft)
        .map(TrainingSetPayload)
        .map(MemoryPayload::TrainingSet)
}

/// Admit a parametric patch manifest payload.
pub fn admit_parametric_patch(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::ParametricPatch, draft)
        .map(ParametricPatchPayload)
        .map(MemoryPayload::ParametricPatch)
}

/// Admit a compiled task image payload.
pub fn admit_task_image(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::TaskImage, draft)
        .map(TaskImagePayload)
        .map(MemoryPayload::TaskImage)
}

/// Admit an activation reference payload.
pub fn admit_activation(draft: PayloadDraft) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::Activation, draft)
        .map(ActivationPayload)
        .map(MemoryPayload::Activation)
}

/// Admit a learned latent memory store manifest payload. It binds the store
/// manifest as its attachment and, as evidence, the admitted sources it
/// encodes, of any family except activations and latent encodings; the rows a
/// reader builds from them are opaque to the IR.
// r[impl memory_payloads.families]
pub fn admit_latent_encoding(
    draft: PayloadDraft,
) -> Result<MemoryPayload, super::error::PayloadError> {
    super::invariants::admit_record(super::model::ArtifactFamily::LatentEncoding, draft)
        .map(LatentEncodingPayload)
        .map(MemoryPayload::LatentEncoding)
}

/// Reject an admitted payload when a caller requests another family.
pub fn require_payload_family(
    payload: &MemoryPayload,
    expected: super::model::ArtifactFamily,
) -> Result<(), super::error::PayloadError> {
    let observed = payload.family();
    if observed == expected {
        Ok(())
    } else {
        Err(super::error::PayloadError::PayloadFamilyMismatch { expected, observed })
    }
}
