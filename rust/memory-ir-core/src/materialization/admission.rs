/// Admit complete candidate bindings without loading, training, or promotion.
///
/// A trained derivative binds its whole recipe, including optimizer and seed
/// policy. A direct edit binds its editor, transcript, internalized probe set and
/// optional label source, a positive probe budget, and its edited coordinates; it
/// never needs an invented optimizer or seed. A revised direct edit is refused
/// here and must be admitted against its parent with [`admit_revision`].
///
/// A fallback runs with the adapter omitted, so a draft whose fallback names the
/// manifest itself is refused here and by [`admit_revision`].
// r[impl parametric_memory.manifest]
// r[impl parametric_memory.coordinator]
pub fn admit_manifest(draft: super::ManifestDraft) -> Result<super::AdapterManifest, super::Error> {
    validate_draft(&draft)?;
    if let super::Derivation::DirectEdit(edit) = &draft.derivation {
        if edit.parent.is_some() {
            return Err(super::Error::UnverifiedRevision);
        }
    }
    Ok(super::AdapterManifest(draft))
}

/// Admit a direct edit that revises an admitted direct-edit parent.
///
/// The revision names that parent, edits the same base model, records its own
/// transcript, and keeps every parent source unchanged, so drift in the parent's
/// sources taints the revision too. Label inputs added by the revision belong to
/// it alone: their drift leaves the parent admissible. Its fallback, which runs
/// with the adapter omitted, names neither the revision nor its parent edit.
// r[impl parametric_memory.manifest]
pub fn admit_revision(
    parent: &super::AdapterManifest,
    draft: super::ManifestDraft,
) -> Result<super::AdapterManifest, super::Error> {
    validate_draft(&draft)?;
    validate_revision(parent.bindings(), &draft)?;
    Ok(super::AdapterManifest(draft))
}

fn validate_draft(draft: &super::ManifestDraft) -> Result<(), super::Error> {
    validate_identities(draft)?;
    if draft.fallback.identity == draft.identity {
        return Err(super::Error::FallbackIsManifest);
    }
    validate_sources(&draft.sources)?;
    if draft.tensor.bytes == 0 {
        return Err(super::Error::EmptyTensor);
    }
    validate_edit(draft)?;
    if let Some(coordinator) = draft.coordinator {
        required(coordinator.action_protocol, "coordinator.action_protocol")?;
        required(coordinator.repository_epoch, "coordinator.repository_epoch")?;
    }
    debug_assert_ne!(draft.fallback.identity, draft.identity);
    debug_assert!(!draft.sources.is_empty());
    debug_assert!(draft.sources.len() <= super::MAX_SOURCES);
    Ok(())
}

fn validate_identities(draft: &super::ManifestDraft) -> Result<(), super::Error> {
    let leading = [
        (draft.identity, "manifest"),
        (draft.base_model.content_identity(), "base_model"),
        (draft.evidence_set.content_identity(), "evidence_set"),
    ];
    let trailing = [
        (draft.tensor.delta, "tensor.delta"),
        (draft.tensor.format, "tensor.format"),
        (draft.compiler.content_identity(), "compiler"),
        (draft.policy, "policy"),
        (draft.verification_report, "verification_report"),
        (draft.task_scope, "task_scope"),
        (draft.fallback.identity, "fallback"),
        (
            draft.fallback.disable_verification,
            "fallback.disable_verification",
        ),
    ];
    for (identity, field) in leading {
        required(identity, field)?;
    }
    validate_derivation_identities(&draft.derivation)?;
    for (identity, field) in trailing {
        required(identity, field)?;
    }
    debug_assert_ne!(draft.base_model.content_identity().digest_bytes(), [0; 32]);
    debug_assert_ne!(
        draft.evidence_set.content_identity().digest_bytes(),
        [0; 32]
    );
    Ok(())
}

fn validate_derivation_identities(derivation: &super::Derivation) -> Result<(), super::Error> {
    match derivation {
        super::Derivation::Trained(training) => {
            let identities = [
                (training.semantic_inputs, "training.semantic_inputs"),
                (training.code, "training.code"),
                (training.optimizer, "training.optimizer"),
                (training.seed_policy, "training.seed_policy"),
            ];
            for (identity, field) in identities {
                required(identity, field)?;
            }
        }
        super::Derivation::DirectEdit(edit) => {
            let identities = [
                (edit.editor, "edit.editor"),
                (edit.transcript, "edit.transcript"),
                (edit.edited_coordinates.identity, "edit.edited_coordinates"),
            ];
            for (identity, field) in identities {
                required(identity, field)?;
            }
            if let Some(parent) = edit.parent {
                required(parent, "edit.parent")?;
            }
        }
    }
    Ok(())
}

/// Check the structure of a direct edit once its sources are known to be valid.
fn validate_edit(draft: &super::ManifestDraft) -> Result<(), super::Error> {
    let super::Derivation::DirectEdit(edit) = &draft.derivation else {
        return Ok(());
    };
    if edit.probe_budget.forward_passes == 0 || edit.probe_budget.code_runs == 0 {
        return Err(super::Error::EmptyProbeBudget);
    }
    let coordinates = edit.edited_coordinates;
    if coordinates.total_count == 0 || coordinates.nonzero_count > coordinates.total_count {
        return Err(super::Error::InvalidCoordinateCounts);
    }
    let probe = edit_input(draft, &edit.probe_set).ok_or(super::Error::UnboundProbeSet)?;
    let labels = match &edit.label_inputs {
        None => None,
        Some(artifact) if *artifact == edit.probe_set => {
            return Err(super::Error::LabelsShareProbeSet);
        }
        Some(artifact) => {
            Some(edit_input(draft, artifact).ok_or(super::Error::UnboundLabelInputs)?)
        }
    };
    if core::iter::once(probe)
        .chain(labels)
        .any(|source| source.role != super::SourceRole::Internalized)
    {
        return Err(super::Error::EditInputReadAtInference);
    }
    Ok(())
}

fn edit_input<'a>(
    draft: &'a super::ManifestDraft,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Option<&'a super::SourceDependency> {
    draft
        .sources
        .iter()
        .find(|source| source.artifact == *artifact)
}

/// Check a revision's lineage, then that its fallback is not the parent edit;
/// `validate_draft` already refused a fallback naming the revision itself.
fn validate_revision(
    parent: &super::ManifestDraft,
    draft: &super::ManifestDraft,
) -> Result<(), super::Error> {
    validate_lineage(parent, draft).map_err(super::Error::Revision)?;
    if draft.fallback.identity == parent.identity {
        return Err(super::Error::FallbackIsManifest);
    }
    debug_assert_ne!(draft.fallback.identity, parent.identity);
    Ok(())
}

fn validate_lineage(
    parent: &super::ManifestDraft,
    draft: &super::ManifestDraft,
) -> Result<(), super::RevisionError> {
    let super::Derivation::DirectEdit(prior) = &parent.derivation else {
        return Err(super::RevisionError::ParentNotEdit);
    };
    let super::Derivation::DirectEdit(edit) = &draft.derivation else {
        return Err(super::RevisionError::ParentMismatch);
    };
    if edit.parent != Some(parent.identity) || draft.identity == parent.identity {
        return Err(super::RevisionError::ParentMismatch);
    }
    if draft.base_model != parent.base_model {
        return Err(super::RevisionError::BaseModelMismatch);
    }
    if edit.transcript == prior.transcript {
        return Err(super::RevisionError::TranscriptReused);
    }
    if !parent
        .sources
        .iter()
        .all(|source| draft.sources.contains(source))
    {
        return Err(super::RevisionError::ParentSourceDropped);
    }
    Ok(())
}

pub(super) fn validate_sources(sources: &[super::SourceDependency]) -> Result<(), super::Error> {
    if sources.is_empty() || sources.len() > super::MAX_SOURCES {
        return Err(super::Error::InvalidSourceCount);
    }
    let mut artifacts = alloc::collections::BTreeSet::new();
    for source in sources {
        required(source.content, "source.content")?;
        if !artifacts.insert(&source.artifact) {
            return Err(super::Error::DuplicateSource);
        }
    }
    debug_assert_eq!(artifacts.len(), sources.len());
    debug_assert!(artifacts.len() <= super::MAX_SOURCES);
    Ok(())
}

pub(super) fn required(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    field: &'static str,
) -> Result<(), super::Error> {
    if identity.digest_bytes() == [0; 32] {
        return Err(super::Error::MissingIdentity(field));
    }
    Ok(())
}
