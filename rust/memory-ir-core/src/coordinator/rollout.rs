/// Frozen repository and policy epochs for one rollout batch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpochFence {
    /// Rollout batch identity.
    pub batch_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen repository epoch.
    pub repository_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Frozen coordinator policy epoch.
    pub policy_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Batch open time.
    pub opened_at: i64,
    /// Batch boundary time.
    pub closes_at: i64,
}

/// Epochs observed by the shell at one read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpochObservation {
    /// Observed repository epoch.
    pub repository_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Observed coordinator policy epoch.
    pub policy_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observation time.
    pub observed_at: i64,
}

/// Epoch fence or note-buffer rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EpochError {
    /// The fence has an absent identity or an empty time window.
    InvalidFence,
    /// The repository epoch changed inside the batch, or a buffered note names
    /// another repository epoch than the fence.
    RepositoryDrift,
    /// The policy epoch changed inside the batch.
    PolicyDrift,
    /// The observation or note lies outside the batch window.
    OutsideBatch,
    /// Consolidation was requested before the batch boundary.
    BoundaryOpen,
    /// Only admitted memory-note plans enter the buffer: a plan of another
    /// kind, one that would write the repository, or one naming the absent
    /// subject, protocol, or authority decision is refused, and so is a
    /// buffered note naming the absent identity.
    WrongAction,
    /// The buffer is empty at the boundary.
    EmptyBuffer,
    /// The buffer reached its bound, or holds more notes than it.
    BufferFull,
    /// The note identity is already buffered, or is buffered more than once.
    DuplicateNote,
}

/// Untrusted notes buffered inside one fenced batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoteBuffer {
    /// Frozen fence.
    pub fence: EpochFence,
    /// Buffered notes in record order.
    pub notes: alloc::vec::Vec<crate::patch::BufferedNote>,
}

/// Frozen notes handed to candidate-patch consolidation after the boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosedBatch {
    /// Closed repository epoch.
    pub closed_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Policy epoch used by the batch.
    pub policy_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Boundary time.
    pub boundary_closed_at: i64,
    /// Frozen notes.
    pub notes: alloc::vec::Vec<crate::patch::BufferedNote>,
}

/// Open an empty buffer under a validated fence.
pub fn open_batch(fence: EpochFence) -> Result<NoteBuffer, EpochError> {
    if !is_fence_valid(&fence) {
        return Err(EpochError::InvalidFence);
    }
    Ok(NoteBuffer {
        fence,
        notes: alloc::vec::Vec::new(),
    })
}

/// Whether every fence identity is present and the window is not empty.
fn is_fence_valid(fence: &EpochFence) -> bool {
    let identities = [
        fence.batch_identity,
        fence.repository_epoch.content_identity(),
        fence.policy_epoch,
    ];
    identities
        .iter()
        .all(|identity| identity.digest_bytes() != [0; 32])
        && fence.opened_at < fence.closes_at
}

/// Require a read to observe the frozen epochs inside the batch window.
///
/// A fence [`open_batch`] refuses bounds no read: it is
/// [`EpochError::InvalidFence`], before the window is checked.
pub fn check_read(fence: &EpochFence, observation: &EpochObservation) -> Result<(), EpochError> {
    if !is_fence_valid(fence) {
        return Err(EpochError::InvalidFence);
    }
    if observation.observed_at < fence.opened_at || observation.observed_at >= fence.closes_at {
        return Err(EpochError::OutsideBatch);
    }
    if observation.repository_epoch != fence.repository_epoch {
        return Err(EpochError::RepositoryDrift);
    }
    if observation.policy_epoch != fence.policy_epoch {
        return Err(EpochError::PolicyDrift);
    }
    Ok(())
}

/// Buffer one admitted memory-note plan without touching repository state.
///
/// A fence [`open_batch`] refuses is [`EpochError::InvalidFence`], first. The
/// plan must be one [`admit_action`](super::admit_action) could produce: a
/// memory note that writes no repository memory and names a present subject,
/// protocol, and authority decision; any other plan is
/// [`EpochError::WrongAction`].
pub fn buffer_note(
    mut buffer: NoteBuffer,
    plan: &super::ActionPlan,
    recorded_at: i64,
) -> Result<NoteBuffer, EpochError> {
    if !is_fence_valid(&buffer.fence) {
        return Err(EpochError::InvalidFence);
    }
    let identities = [
        plan.proposal.subject,
        plan.proposal.protocol,
        plan.authority_decision,
    ];
    let is_admitted_note = plan.proposal.kind == super::ActionKind::ProposeMemoryNote
        && !plan.is_repository_write
        && identities
            .iter()
            .all(|identity| identity.digest_bytes() != [0; 32]);
    if !is_admitted_note {
        return Err(EpochError::WrongAction);
    }
    if recorded_at < buffer.fence.opened_at || recorded_at >= buffer.fence.closes_at {
        return Err(EpochError::OutsideBatch);
    }
    if buffer.notes.len() >= usize::from(super::MAX_BUFFERED_NOTES) {
        return Err(EpochError::BufferFull);
    }
    let identity = plan.proposal.subject;
    if buffer.notes.iter().any(|note| note.identity == identity) {
        return Err(EpochError::DuplicateNote);
    }
    debug_assert!(buffer.notes.len() < usize::from(super::MAX_BUFFERED_NOTES));
    debug_assert!(recorded_at < buffer.fence.closes_at);
    buffer.notes.push(crate::patch::BufferedNote {
        identity,
        epoch: buffer.fence.repository_epoch,
        recorded_at,
    });
    Ok(buffer)
}

/// Close the batch at its boundary and freeze its notes for consolidation.
///
/// A buffer's fields are public, so closing rechecks them: a fence
/// [`open_batch`] refuses is [`EpochError::InvalidFence`]. Then more than
/// [`MAX_BUFFERED_NOTES`](super::MAX_BUFFERED_NOTES) notes are
/// [`EpochError::BufferFull`], a note naming the absent identity is
/// [`EpochError::WrongAction`], a repeated note identity is
/// [`EpochError::DuplicateNote`], a note under another repository epoch is
/// [`EpochError::RepositoryDrift`], and a note recorded outside
/// `[opened_at, closes_at)` is [`EpochError::OutsideBatch`].
pub fn close_batch(buffer: NoteBuffer, current_time: i64) -> Result<ClosedBatch, EpochError> {
    if !is_fence_valid(&buffer.fence) {
        return Err(EpochError::InvalidFence);
    }
    if current_time < buffer.fence.closes_at {
        return Err(EpochError::BoundaryOpen);
    }
    if buffer.notes.is_empty() {
        return Err(EpochError::EmptyBuffer);
    }
    check_notes(&buffer.fence, &buffer.notes)?;
    debug_assert!(buffer
        .notes
        .iter()
        .all(|note| note.epoch == buffer.fence.repository_epoch));
    debug_assert!(buffer
        .notes
        .iter()
        .all(|note| note.recorded_at < buffer.fence.closes_at));
    Ok(ClosedBatch {
        closed_epoch: buffer.fence.repository_epoch,
        policy_epoch: buffer.fence.policy_epoch,
        boundary_closed_at: buffer.fence.closes_at,
        notes: buffer.notes,
    })
}

/// Recheck buffered notes against the fence they were recorded under.
fn check_notes(fence: &EpochFence, notes: &[crate::patch::BufferedNote]) -> Result<(), EpochError> {
    if notes.len() > usize::from(super::MAX_BUFFERED_NOTES) {
        return Err(EpochError::BufferFull);
    }
    if notes
        .iter()
        .any(|note| note.identity.digest_bytes() == [0; 32])
    {
        return Err(EpochError::WrongAction);
    }
    let mut identities = alloc::collections::BTreeSet::new();
    if !notes.iter().all(|note| identities.insert(note.identity)) {
        return Err(EpochError::DuplicateNote);
    }
    if notes
        .iter()
        .any(|note| note.epoch != fence.repository_epoch)
    {
        return Err(EpochError::RepositoryDrift);
    }
    if notes
        .iter()
        .any(|note| note.recorded_at < fence.opened_at || note.recorded_at >= fence.closes_at)
    {
        return Err(EpochError::OutsideBatch);
    }
    Ok(())
}
