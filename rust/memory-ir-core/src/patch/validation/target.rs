#[derive(Clone, Copy)]
pub struct TargetParts {
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    surface: crate::patch::ChangedSurface,
    expected: crate::patch::ExpectedEffect,
}

pub fn validate(
    operation: &crate::patch::OperationDraft,
    context: &crate::patch::ValidationContext,
) -> Result<Option<crate::patch::TargetBinding>, crate::patch::PatchError> {
    match (operation.kind, operation.target) {
        // A no-op or an abstention changes nothing, so it names no target and
        // depends on nothing.
        (crate::patch::OperationKind::Noop, crate::patch::TargetSelector::None)
            if operation.abstention.is_none() && operation.dependencies.is_empty() =>
        {
            Ok(None)
        }
        (crate::patch::OperationKind::Abstain, crate::patch::TargetSelector::None)
            if operation.abstention.is_some() && operation.dependencies.is_empty() =>
        {
            Ok(None)
        }
        (crate::patch::OperationKind::Noop | crate::patch::OperationKind::Abstain, _) => {
            Err(crate::patch::PatchError::TerminalOperationMismatch)
        }
        // Abstention detail belongs only to an abstention.
        _ if operation.abstention.is_some() => Err(crate::patch::PatchError::AbstentionMismatch),
        (
            _,
            crate::patch::TargetSelector::None | crate::patch::TargetSelector::AllRelated { .. },
        ) => Err(crate::patch::PatchError::TargetNotExact),
        (
            kind,
            crate::patch::TargetSelector::Exact {
                family,
                identity,
                surface,
                expected,
            },
        ) => validate_existing(
            kind,
            TargetParts {
                family,
                identity,
                surface,
                expected,
            },
            context,
        ),
        (
            kind,
            crate::patch::TargetSelector::DeclaredNew {
                family,
                identity,
                surface,
                expected,
            },
        ) => validate_new(
            kind,
            TargetParts {
                family,
                identity,
                surface,
                expected,
            },
            context,
        ),
    }
}

pub fn validate_existing(
    kind: crate::patch::OperationKind,
    parts: TargetParts,
    context: &crate::patch::ValidationContext,
) -> Result<Option<crate::patch::TargetBinding>, crate::patch::PatchError> {
    let is_valid_kind = matches!(
        (kind, parts.expected),
        (
            crate::patch::OperationKind::Update,
            crate::patch::ExpectedEffect::ReplaceVersion
        ) | (
            crate::patch::OperationKind::Supersede,
            crate::patch::ExpectedEffect::SupersedeTarget
        )
    );
    let is_existing = context
        .artifacts
        .iter()
        .any(|fact| fact.identity == parts.identity && fact.family == parts.family && fact.active);
    // A declared target is an existing artifact, so the absent digest cannot
    // name one even when the supplied facts carry it.
    super::validate_identity(parts.identity, "existing-target")?;
    // A learned proposal changes neither a verified claim nor a latent store,
    // which only its encoding pipeline produces.
    let is_unchangeable = matches!(
        parts.family,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim
            | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::LatentEncoding
    );
    if !is_valid_kind || is_unchangeable {
        return Err(crate::patch::PatchError::OperationFamilyMismatch);
    }
    if !is_existing || parts.surface == crate::patch::ChangedSurface::None {
        return Err(crate::patch::PatchError::ExistingTargetMismatch);
    }
    debug_assert!(is_valid_kind);
    debug_assert!(is_existing);
    Ok(Some(binding(parts, false)))
}

pub fn validate_new(
    kind: crate::patch::OperationKind,
    parts: TargetParts,
    context: &crate::patch::ValidationContext,
) -> Result<Option<crate::patch::TargetBinding>, crate::patch::PatchError> {
    super::validate_identity(parts.identity, "new-target")?;
    if context
        .artifacts
        .iter()
        .any(|fact| fact.identity == parts.identity)
    {
        return Err(crate::patch::PatchError::NewTargetExists);
    }
    if !new_family_matches(kind, parts) || parts.surface == crate::patch::ChangedSurface::None {
        return Err(crate::patch::PatchError::OperationFamilyMismatch);
    }
    debug_assert!(new_family_matches(kind, parts));
    debug_assert!(context
        .artifacts
        .iter()
        .all(|fact| fact.identity != parts.identity));
    Ok(Some(binding(parts, true)))
}

pub fn new_family_matches(kind: crate::patch::OperationKind, parts: TargetParts) -> bool {
    matches!(
        (kind, parts.family, parts.expected),
        (
            crate::patch::OperationKind::Add,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Hypothesis
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingSet
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage
                | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation,
            crate::patch::ExpectedEffect::CreateCandidate
        ) | (
            crate::patch::OperationKind::PreserveConflict,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict,
            crate::patch::ExpectedEffect::PreserveConflict
        ) | (
            crate::patch::OperationKind::ProposeRule,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            crate::patch::ExpectedEffect::CreateCandidate
        ) | (
            crate::patch::OperationKind::ProposeSkill,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill,
            crate::patch::ExpectedEffect::CreateCandidate
        ) | (
            crate::patch::OperationKind::RequestTraining,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest,
            crate::patch::ExpectedEffect::RequestTraining
        )
    )
}

const fn binding(parts: TargetParts, is_new: bool) -> crate::patch::TargetBinding {
    crate::patch::TargetBinding {
        family: parts.family,
        identity: parts.identity,
        surface: parts.surface,
        expected: parts.expected,
        is_new,
    }
}
