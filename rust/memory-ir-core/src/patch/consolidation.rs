/// Consolidate a frozen note buffer into a candidate-only validation plan.
pub fn consolidate(
    request: super::ConsolidationRequest,
) -> Result<super::ValidationPlan, super::PatchError> {
    validate_boundary(
        request.proposal.parent_epoch,
        request.closed_epoch,
        request.boundary_closed_at,
        request.current_time,
        &request.notes,
        &request.validation,
    )?;
    validate_note_bindings(&request)?;
    let plan = super::validate_proposal(request.proposal, &request.validation)?;
    debug_assert!(!plan.transaction_begun);
    debug_assert!(!plan.candidate.has_promotion_authority());
    Ok(plan)
}

/// Refuse, before any proposer runs, the consolidation facts no proposal can
/// change.
///
/// `parent_epoch` is the parent the proposer is asked to extend; the other
/// arguments are the fields of the later [`super::ConsolidationRequest`]. Each
/// refusal is the error [`consolidate`] returns for the same fact:
/// [`super::PatchError::EpochBoundaryOpen`] while the current time is before
/// the close; [`super::PatchError::ParentEpochMismatch`] for a parent or
/// context epoch other than the closed one, or a context clock other than the
/// current time; [`super::PatchError::NoteBindingMismatch`] for a note buffer
/// that is empty, longer than 128 notes, from another epoch, recorded at or
/// after the close, or naming one note twice or the absent identity;
/// [`super::PatchError::InvalidIdentity`] for the absent epoch;
/// [`super::PatchError::ProposalAuthorityDenied`] (or `InvalidIdentity` for an
/// absent decision) for proposal authority that is denied, observed after the
/// current time, expired, or without one exact family list; and
/// `InvalidIdentity` for a context listing one evidence or artifact fact
/// twice. Passing admits nothing: [`consolidate`] repeats every check.
pub fn validate_frozen_inputs(
    parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    closed_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    boundary_closed_at: i64,
    current_time: i64,
    notes: &[super::BufferedNote],
    validation: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    validate_boundary(
        parent_epoch,
        closed_epoch,
        boundary_closed_at,
        current_time,
        notes,
        validation,
    )?;
    validate_note_identities(notes)?;
    super::validation::validate_identity(parent_epoch.content_identity(), "parent-epoch")?;
    super::validation::validate_proposal_authority(validation)?;
    super::validation::validate_context_facts(validation)?;
    debug_assert!(current_time >= boundary_closed_at);
    debug_assert_eq!(parent_epoch, closed_epoch);
    Ok(())
}

fn validate_boundary(
    parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    closed_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    boundary_closed_at: i64,
    current_time: i64,
    notes: &[super::BufferedNote],
    validation: &super::ValidationContext,
) -> Result<(), super::PatchError> {
    if current_time < boundary_closed_at {
        return Err(super::PatchError::EpochBoundaryOpen);
    }
    if parent_epoch != closed_epoch
        || validation.current_epoch != closed_epoch
        || validation.current_time != current_time
    {
        return Err(super::PatchError::ParentEpochMismatch);
    }
    let is_count_invalid = notes.is_empty() || notes.len() > super::data::MAX_INPUTS;
    // The close instant is outside the batch, as for the coordinator's
    // buffer_note: a frozen note was recorded strictly before it.
    let is_note_invalid = notes
        .iter()
        .any(|note| note.epoch != closed_epoch || note.recorded_at >= boundary_closed_at);
    if is_count_invalid || is_note_invalid {
        return Err(super::PatchError::NoteBindingMismatch);
    }
    debug_assert!(current_time >= boundary_closed_at);
    debug_assert_eq!(parent_epoch, closed_epoch);
    Ok(())
}

fn validate_note_bindings(request: &super::ConsolidationRequest) -> Result<(), super::PatchError> {
    validate_note_identities(&request.notes)?;
    let mut observed: alloc::vec::Vec<_> = request.notes.iter().map(|note| note.identity).collect();
    let mut proposed = request.proposal.input_notes.clone();
    observed.sort_unstable();
    proposed.sort_unstable();
    if observed != proposed {
        return Err(super::PatchError::NoteBindingMismatch);
    }
    debug_assert_eq!(observed.len(), request.notes.len());
    debug_assert_eq!(observed, proposed);
    Ok(())
}

// Each frozen note is named once, and never by the absent identity.
fn validate_note_identities(notes: &[super::BufferedNote]) -> Result<(), super::PatchError> {
    let mut identities = alloc::collections::BTreeSet::new();
    if !notes
        .iter()
        .all(|note| note.identity.digest_bytes() != [0; 32] && identities.insert(note.identity))
    {
        return Err(super::PatchError::NoteBindingMismatch);
    }
    debug_assert_eq!(identities.len(), notes.len());
    Ok(())
}
