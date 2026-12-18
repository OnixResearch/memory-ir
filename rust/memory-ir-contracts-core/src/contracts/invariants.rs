#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PayloadRecord {
    pub family: super::model::ArtifactFamily,
    pub schema_version: u16,
    pub content: super::model::DomainText,
    pub inputs: alloc::vec::Vec<super::model::DomainText>,
    pub references: alloc::vec::Vec<super::model::ArtifactReference>,
    pub evidence_kind: Option<super::model::EvidenceRecordKind>,
    pub attachment_identity: Option<crate::types::ContentIdentity>,
}

pub(super) fn admit_record(
    family: super::model::ArtifactFamily,
    mut draft: super::families::PayloadDraft,
) -> Result<PayloadRecord, super::error::PayloadError> {
    if draft.schema_version == 0 {
        return Err(super::error::PayloadError::UnknownVersion {
            family,
            version: draft.schema_version,
        });
    }
    require_bounded("payload.inputs", draft.inputs.len(), false)?;
    require_bounded("payload.references", draft.references.len(), false)?;
    debug_assert!(draft.inputs.len() <= 64);
    debug_assert!(draft.references.len() <= 64);
    draft.inputs.sort();
    draft.references.sort();
    if has_duplicate_inputs(&draft.inputs) || has_duplicate_references(&draft.references) {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "payload.duplicate_value",
        });
    }
    // Every identity a payload binds must name content: the all-zero digest is
    // the absent identity, whether the reference is required or optional.
    let has_absent_identity = draft
        .references
        .iter()
        .any(|reference| is_zero(reference.content_identity()))
        || draft.attachment_identity.is_some_and(is_zero);
    if has_absent_identity {
        return Err(super::error::PayloadError::MissingIdentity);
    }
    if has_identity_family_conflict(&draft.references) {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "payload.identity_family",
        });
    }
    validate_family(family, &draft)?;
    Ok(PayloadRecord {
        family,
        schema_version: draft.schema_version,
        content: draft.content,
        inputs: draft.inputs,
        references: draft.references,
        evidence_kind: draft.evidence_kind,
        attachment_identity: draft.attachment_identity,
    })
}

/// The all-zero digest is the absent identity.
pub(crate) fn is_zero(identity: crate::types::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

pub(crate) fn has_duplicate_inputs(values: &[super::model::DomainText]) -> bool {
    values
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
}

pub(crate) fn has_duplicate_references(values: &[super::model::ArtifactReference]) -> bool {
    values
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
}

/// One content identity decodes to one family, so two references that bind it
/// with different expected families can never both resolve. A payload holds at
/// most 64 references, so every pair is compared without allocating.
pub(crate) fn has_identity_family_conflict(values: &[super::model::ArtifactReference]) -> bool {
    values.iter().enumerate().any(|(index, left)| {
        values.iter().skip(index.saturating_add(1)).any(|right| {
            left.content_identity() == right.content_identity()
                && left.expected_family() != right.expected_family()
        })
    })
}

// r[impl memory_payloads.invariants]
pub(crate) fn validate_family(
    family: super::model::ArtifactFamily,
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    debug_assert!(draft.inputs.len() <= 64);
    debug_assert!(draft.references.len() <= 64);
    // Evidence semantics belong to evidence records only.
    if family != super::model::ArtifactFamily::Evidence && draft.evidence_kind.is_some() {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "evidence.record_kind",
        });
    }
    // Every family names its own contract, so a family added later cannot
    // fall through to another family's rules.
    match family {
        super::model::ArtifactFamily::Evidence => require_evidence_kind(draft),
        super::model::ArtifactFamily::Episode
        | super::model::ArtifactFamily::CandidateClaim
        | super::model::ArtifactFamily::Hypothesis => {
            require_references(draft, super::model::ReferenceRole::Evidence, None)
        }
        super::model::ArtifactFamily::VerifiedClaim => require_verified_claim(draft),
        super::model::ArtifactFamily::Conflict => require_conflict(draft),
        super::model::ArtifactFamily::SymbolicRule => require_rule(draft),
        super::model::ArtifactFamily::TypedSkill => require_tests(draft),
        super::model::ArtifactFamily::TrainingRequest => require_training_request(draft),
        super::model::ArtifactFamily::TrainingSet => require_training_set(draft),
        super::model::ArtifactFamily::ParametricPatch => require_patch(draft),
        super::model::ArtifactFamily::TaskImage => require_task_image(draft),
        super::model::ArtifactFamily::Activation => require_activation(draft),
        super::model::ArtifactFamily::LatentEncoding => require_latent_encoding(draft),
    }
}

fn require_evidence_kind(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    if draft.evidence_kind.is_some() {
        Ok(())
    } else {
        Err(super::error::PayloadError::InvalidCollection {
            field: "evidence.record_kind",
        })
    }
}

fn require_verified_claim(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    require_references(draft, super::model::ReferenceRole::Evidence, None)?;
    require_references(
        draft,
        super::model::ReferenceRole::Policy,
        Some(super::model::ArtifactFamily::SymbolicRule),
    )
}

pub(crate) fn require_conflict(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    let mut claims = draft.references.iter().filter(|reference| {
        reference.expected_family() == super::model::ArtifactFamily::CandidateClaim
            || reference.expected_family() == super::model::ArtifactFamily::VerifiedClaim
    });
    // A conflict is a disagreement between two claims, so it names exactly two
    // claim identities, and they differ: a claim does not conflict with itself.
    let is_claim_pair = match (claims.next(), claims.next(), claims.next()) {
        (Some(left), Some(right), None) => left.content_identity() != right.content_identity(),
        _ => false,
    };
    if is_claim_pair {
        Ok(())
    } else {
        Err(super::error::PayloadError::InvalidCollection {
            field: "conflict.claims",
        })
    }
}

fn require_rule(draft: &super::families::PayloadDraft) -> Result<(), super::error::PayloadError> {
    require_bounded("rule.inputs", draft.inputs.len(), true)?;
    require_references(draft, super::model::ReferenceRole::Policy, None)
}

fn require_tests(draft: &super::families::PayloadDraft) -> Result<(), super::error::PayloadError> {
    require_references(
        draft,
        super::model::ReferenceRole::Test,
        Some(super::model::ArtifactFamily::Evidence),
    )
}

fn require_training_request(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    require_references(draft, super::model::ReferenceRole::Evidence, None)?;
    require_references(draft, super::model::ReferenceRole::Policy, None)
}

fn require_training_set(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    require_references(
        draft,
        super::model::ReferenceRole::Evidence,
        Some(super::model::ArtifactFamily::Episode),
    )
}

fn require_patch(draft: &super::families::PayloadDraft) -> Result<(), super::error::PayloadError> {
    if draft.attachment_identity.is_none() {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "parametric_patch.manifest_identity",
        });
    }
    require_references(draft, super::model::ReferenceRole::Compiler, None)
}

fn require_task_image(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    require_references(draft, super::model::ReferenceRole::Compiler, None)?;
    require_references(draft, super::model::ReferenceRole::Policy, None)?;
    require_references(draft, super::model::ReferenceRole::Evidence, None)
}

fn require_activation(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    require_references(
        draft,
        super::model::ReferenceRole::Evidence,
        Some(super::model::ArtifactFamily::TaskImage),
    )?;
    require_references(
        draft,
        super::model::ReferenceRole::Compiler,
        Some(super::model::ArtifactFamily::ParametricPatch),
    )
}

// A latent encoding names the store manifest it represents, and binds the
// admitted sources it encodes as evidence. A store encodes persistent sources,
// so no evidence reference may name transient activation state or another
// store's encoding. The query-time rows a reader builds are opaque here. The
// source family is checked after the evidence role, but the two cannot both
// fail: an unencodable source is itself an evidence reference.
// r[impl memory_payloads.invariants]
fn require_latent_encoding(
    draft: &super::families::PayloadDraft,
) -> Result<(), super::error::PayloadError> {
    if draft.attachment_identity.is_none() {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "latent_encoding.manifest_identity",
        });
    }
    require_references(draft, super::model::ReferenceRole::Evidence, None)?;
    let has_unencodable_source = draft.references.iter().any(|reference| {
        reference.role() == super::model::ReferenceRole::Evidence
            && !is_encodable_source(reference.expected_family())
    });
    if has_unencodable_source {
        return Err(super::error::PayloadError::InvalidCollection {
            field: "latent_encoding.source_family",
        });
    }
    Ok(())
}

// Every family is classified, so a family added later must be judged here
// before this crate compiles, rather than becoming encodable by default.
const fn is_encodable_source(family: super::model::ArtifactFamily) -> bool {
    match family {
        super::model::ArtifactFamily::Evidence
        | super::model::ArtifactFamily::Episode
        | super::model::ArtifactFamily::CandidateClaim
        | super::model::ArtifactFamily::VerifiedClaim
        | super::model::ArtifactFamily::Conflict
        | super::model::ArtifactFamily::Hypothesis
        | super::model::ArtifactFamily::SymbolicRule
        | super::model::ArtifactFamily::TypedSkill
        | super::model::ArtifactFamily::TrainingRequest
        | super::model::ArtifactFamily::TrainingSet
        | super::model::ArtifactFamily::ParametricPatch
        | super::model::ArtifactFamily::TaskImage => true,
        super::model::ArtifactFamily::Activation | super::model::ArtifactFamily::LatentEncoding => {
            false
        }
    }
}

pub(crate) fn require_references(
    draft: &super::families::PayloadDraft,
    role: super::model::ReferenceRole,
    family: Option<super::model::ArtifactFamily>,
) -> Result<(), super::error::PayloadError> {
    debug_assert!(draft.inputs.len() <= 64);
    debug_assert!(draft.references.len() <= 64);
    let has_role = draft
        .references
        .iter()
        .any(|reference| reference.role() == role);
    if !has_role {
        return missing_role(draft, role);
    }
    let Some(expected_family) = family else {
        return Ok(());
    };
    // Every reference in the role must carry the family, not just one of them;
    // the first that does not, in canonical order, is reported.
    let mismatch = draft.references.iter().find(|reference| {
        reference.role() == role && reference.expected_family() != expected_family
    });
    if let Some(reference) = mismatch {
        return Err(super::error::PayloadError::ReferenceFamilyMismatch {
            expected: expected_family,
            observed: reference.expected_family(),
        });
    }
    Ok(())
}

fn missing_role(
    draft: &super::families::PayloadDraft,
    role: super::model::ReferenceRole,
) -> Result<(), super::error::PayloadError> {
    if let Some(reference) = draft.references.first() {
        return Err(super::error::PayloadError::ReferenceRoleMismatch {
            expected: role,
            observed: reference.role(),
        });
    }
    Err(super::error::PayloadError::InvalidCollection {
        field: reference_field(role),
    })
}

pub(crate) fn reference_field(role: super::model::ReferenceRole) -> &'static str {
    if role == super::model::ReferenceRole::Compiler {
        return "references.compiler";
    }
    if role == super::model::ReferenceRole::Policy {
        return "references.policy";
    }
    if role == super::model::ReferenceRole::Evidence {
        return "references.evidence";
    }
    if role == super::model::ReferenceRole::Predecessor {
        return "references.predecessor";
    }
    "references.test"
}

pub(crate) fn require_bounded(
    field: &'static str,
    count: usize,
    require_non_empty: bool,
) -> Result<(), super::error::PayloadError> {
    let is_empty_rejected = require_non_empty && count == 0;
    if is_empty_rejected || count > 64 {
        Err(super::error::PayloadError::InvalidCollection { field })
    } else {
        Ok(())
    }
}
