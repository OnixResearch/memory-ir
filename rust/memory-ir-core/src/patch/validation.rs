mod target;

/// Admit one model-neutral bounded proposer request.
pub fn admit_model_request(
    request: super::ModelRequest,
) -> Result<super::ModelRequest, super::PatchError> {
    let context_count = neural_stream_memory_ir_contracts_core::ItemCount::from_items(
        u64::try_from(request.context.len()).map_err(|_| super::PatchError::ModelBudgetExceeded)?,
    );
    let is_input_invalid = request.input_limit.items() == 0
        || request.input_limit.items() > 128
        || context_count > request.input_limit;
    let is_output_invalid =
        request.operation_limit.items() == 0 || request.operation_limit.items() > 32;
    if is_input_invalid || is_output_invalid {
        return Err(super::PatchError::ModelBudgetExceeded);
    }
    // A request names each artifact family at most once, so at most all 14.
    if request.available_families.is_empty() || request.available_families.len() > 14 {
        return Err(super::PatchError::InvalidCount {
            field: "available-families",
        });
    }
    validate_identity(request.parent_epoch.content_identity(), "parent-epoch")?;
    validate_identities(&request.context, "model-context")?;
    if has_duplicate(&request.context) || has_duplicate(&request.available_families) {
        return Err(super::PatchError::InvalidIdentity {
            field: "model-request-duplicate",
        });
    }
    debug_assert!(context_count <= request.input_limit);
    debug_assert!(request.operation_limit.items() <= 32);
    Ok(request)
}

/// Validate one untrusted proposal without beginning a transaction.
pub fn validate_proposal(
    draft: super::ProposalDraft,
    context: &super::ValidationContext,
) -> Result<super::ValidationPlan, super::PatchError> {
    validate_envelope(&draft, context)?;
    let mut operations = alloc::vec::Vec::with_capacity(draft.operations.len());
    for operation in &draft.operations {
        operations.push(validate_operation(operation, context)?);
    }
    // One operation binds each target identity: a candidate never changes one
    // artifact twice, nor declares one new identity twice.
    let mut targets = alloc::collections::BTreeSet::new();
    if !operations
        .iter()
        .filter_map(|operation| operation.target)
        .all(|target| targets.insert(target.identity))
    {
        return Err(super::PatchError::InvalidIdentity {
            field: "duplicate-target",
        });
    }
    let candidate = super::Candidate {
        identity: draft.identity,
        model: draft.model,
        family: draft.family,
        compiler: draft.compiler,
        policy: draft.policy,
        parent_epoch: draft.parent_epoch,
        input_notes: draft.input_notes,
        operations,
    };
    debug_assert!(!candidate.has_promotion_authority());
    debug_assert!(!candidate.operations.is_empty());
    Ok(super::ValidationPlan {
        candidate,
        checks: all_checks(),
        transaction_begun: false,
    })
}

pub fn validate_envelope(
    draft: &super::ProposalDraft,
    context: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    let operation_count = draft.operations.len();
    if operation_count == 0 || operation_count > super::data::MAX_OPERATIONS {
        return Err(super::PatchError::InvalidCount {
            field: "operations",
        });
    }
    if draft.input_notes.len() > super::data::MAX_INPUTS {
        return Err(super::PatchError::InvalidCount {
            field: "input-notes",
        });
    }
    validate_identity(draft.identity.content_identity(), "proposal")?;
    validate_identity(draft.model.content_identity(), "model")?;
    validate_identity(draft.compiler.content_identity(), "compiler")?;
    validate_identity(draft.policy, "policy")?;
    // The absent epoch never names a parent, even when the context's current
    // epoch is that same digest.
    validate_identity(draft.parent_epoch.content_identity(), "parent-epoch")?;
    validate_identities(&draft.input_notes, "input-note")?;
    if has_duplicate(&draft.input_notes) {
        return Err(super::PatchError::InvalidIdentity {
            field: "duplicate-input-note",
        });
    }
    if draft.parent_epoch != context.current_epoch {
        return Err(super::PatchError::ParentEpochMismatch);
    }
    validate_proposal_authority(context)?;
    validate_context_facts(context)?;
    debug_assert!(!draft.operations.is_empty());
    debug_assert_eq!(draft.parent_epoch, context.current_epoch);
    Ok(())
}

pub fn validate_proposal_authority(
    context: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    let authority = &context.authority;
    validate_identity(authority.decision_identity, "proposal-authority")?;
    let current_time = context.current_time;
    if !authority.can_propose || authority.observed_at > current_time {
        return Err(super::PatchError::ProposalAuthorityDenied);
    }
    if current_time >= authority.valid_until {
        return Err(super::PatchError::ProposalAuthorityDenied);
    }
    if authority.allowed_families.is_empty() || has_duplicate(&authority.allowed_families) {
        return Err(super::PatchError::ProposalAuthorityDenied);
    }
    debug_assert!(authority.can_propose);
    debug_assert!(current_time < authority.valid_until);
    Ok(())
}

// Each listed identity names exactly one fact. Copies are refused even when
// they agree; when they differ, an evidence lookup would read the copy it met
// first and an artifact lookup any copy that permits the request.
pub fn validate_context_facts(context: &super::ValidationContext) -> Result<(), super::PatchError> {
    let mut evidence = alloc::collections::BTreeSet::new();
    if !context
        .evidence
        .iter()
        .all(|fact| evidence.insert(fact.identity))
    {
        return Err(super::PatchError::InvalidIdentity {
            field: "duplicate-evidence-fact",
        });
    }
    let mut artifacts = alloc::collections::BTreeSet::new();
    if !context
        .artifacts
        .iter()
        .all(|fact| artifacts.insert(fact.identity))
    {
        return Err(super::PatchError::InvalidIdentity {
            field: "duplicate-artifact-fact",
        });
    }
    debug_assert_eq!(evidence.len(), context.evidence.len());
    debug_assert_eq!(artifacts.len(), context.artifacts.len());
    Ok(())
}

fn validate_operation(
    operation: &super::OperationDraft,
    context: &super::ValidationContext,
) -> Result<super::CandidateOperation, super::PatchError> {
    validate_semantic_evidence(operation, context)?;
    validate_dependencies(&operation.dependencies, context)?;
    validate_conflict_policy(operation)?;
    let target = target::validate(operation, context)?;
    if let Some(binding) = target {
        if !context.authority.allowed_families.contains(&binding.family) {
            return Err(super::PatchError::ProposalAuthorityDenied);
        }
    }
    Ok(super::CandidateOperation {
        kind: operation.kind,
        target,
        evidence: operation.evidence.clone(),
        dependencies: operation.dependencies.clone(),
        abstention: operation.abstention,
    })
}

pub fn validate_semantic_evidence(
    operation: &super::OperationDraft,
    context: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    let evidence = &operation.evidence;
    if evidence.uncertainty_ppm > super::data::SCORE_SCALE {
        return Err(super::PatchError::InvalidUncertainty);
    }
    let total = evidence
        .support
        .len()
        .checked_add(evidence.counterexamples.len())
        .and_then(|count| count.checked_add(evidence.contradictions.len()))
        .ok_or(super::PatchError::InvalidCount {
            field: "semantic-evidence",
        })?;
    if total > super::data::MAX_INPUTS {
        return Err(super::PatchError::InvalidCount {
            field: "semantic-evidence",
        });
    }
    // A semantic operation binds admitted support; counterexamples and
    // contradictions do not stand in for it.
    let is_terminal = matches!(
        operation.kind,
        super::OperationKind::Noop | super::OperationKind::Abstain
    );
    if !is_terminal && evidence.support.is_empty() {
        return Err(super::PatchError::EvidenceNotAdmitted);
    }
    let mut seen = alloc::vec::Vec::with_capacity(total);
    for reference in evidence
        .support
        .iter()
        .chain(&evidence.counterexamples)
        .chain(&evidence.contradictions)
    {
        validate_evidence_reference(*reference, context)?;
        if seen.contains(&reference.identity) {
            return Err(super::PatchError::DuplicateEvidence);
        }
        seen.push(reference.identity);
    }
    debug_assert_eq!(seen.len(), total);
    debug_assert!(evidence.uncertainty_ppm <= super::data::SCORE_SCALE);
    Ok(())
}

fn validate_evidence_reference(
    reference: super::EvidenceReference,
    context: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    // The absent digest never names evidence, even when the supplied facts
    // happen to carry it.
    validate_identity(reference.identity, "evidence")?;
    if reference.role == super::EvidenceRole::ModelNote {
        return Err(super::PatchError::ModelNoteIsNotEvidence);
    }
    let observed = context
        .evidence
        .iter()
        .find(|fact| fact.identity == reference.identity && fact.role == reference.role)
        .ok_or(super::PatchError::EvidenceNotAdmitted)?;
    let is_expired = observed
        .valid_until
        .is_some_and(|valid_until| context.current_time >= valid_until);
    if !observed.admitted || observed.retracted || is_expired {
        return Err(super::PatchError::EvidenceNotAdmitted);
    }
    Ok(())
}

pub fn validate_dependencies(
    dependencies: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
    context: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    let is_count_invalid = dependencies.len() > super::data::MAX_INPUTS;
    let has_missing = dependencies.iter().any(|identity| {
        !context
            .artifacts
            .iter()
            .any(|artifact| artifact.identity == *identity && artifact.active)
    });
    if is_count_invalid || has_duplicate(dependencies) || has_missing {
        return Err(super::PatchError::DependencyMismatch);
    }
    validate_identities(dependencies, "dependency")?;
    debug_assert!(dependencies.len() <= super::data::MAX_INPUTS);
    debug_assert!(!has_missing);
    Ok(())
}

fn validate_conflict_policy(operation: &super::OperationDraft) -> Result<(), super::PatchError> {
    let has_conflict = !operation.evidence.counterexamples.is_empty()
        || !operation.evidence.contradictions.is_empty();
    let is_preserved = matches!(
        operation.kind,
        super::OperationKind::PreserveConflict | super::OperationKind::Abstain
    );
    if has_conflict && !is_preserved {
        return Err(super::PatchError::ConflictMustBePreserved);
    }
    Ok(())
}

fn validate_identities(
    identities: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
    field: &'static str,
) -> Result<(), super::PatchError> {
    for identity in identities {
        validate_identity(*identity, field)?;
    }
    Ok(())
}

pub fn validate_identity(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    field: &'static str,
) -> Result<(), super::PatchError> {
    if identity.digest_bytes() == [0; 32] {
        Err(super::PatchError::InvalidIdentity { field })
    } else {
        Ok(())
    }
}

fn has_duplicate<T: Eq>(values: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(index, value)| values[index.saturating_add(1)..].contains(value))
}

fn all_checks() -> alloc::vec::Vec<super::ValidationCheck> {
    alloc::vec![
        super::ValidationCheck::Schema,
        super::ValidationCheck::Identity,
        super::ValidationCheck::Provenance,
        super::ValidationCheck::Temporal,
        super::ValidationCheck::Dependency,
        super::ValidationCheck::Conflict,
        super::ValidationCheck::Authority,
        super::ValidationCheck::Capability,
        super::ValidationCheck::Target,
    ]
}
