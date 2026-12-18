/// State of external memory during a necessity control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryState {
    /// Valid admitted memory.
    Valid,
    /// Deliberately corrupted memory.
    Corrupted,
    /// Memory withheld.
    Absent,
}

/// Observed outcome of one task under one memory state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NecessityObservation {
    /// Whether success requires valid external memory by construction.
    pub is_memory_required: bool,
    /// Memory state supplied to the arm.
    pub memory: MemoryState,
    /// Admitted memory actions executed.
    pub memory_call_count: u32,
    /// Whether the task passed its correctness gate.
    pub is_task_passed: bool,
}

/// Necessity classification. Fewer calls are never an improvement by themselves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NecessityVerdict {
    /// Memory calls were made and the task passed: with valid memory on a task
    /// that requires it, or with valid, corrupted, or absent memory on a task
    /// that does not.
    MemoryUsed,
    /// The policy stopped using required memory and failed.
    PolicyCollapse,
    /// No memory calls on a task that does not require memory, and it passed.
    InternalizedCandidate,
    /// Without valid memory the required task failed, as designed.
    NecessityConfirmed,
    /// The task failed: despite memory calls with valid memory on a task that
    /// requires it, or with any memory state and call count on a task that
    /// does not.
    TaskFailed,
    /// The required task passed without valid memory, or with valid memory but
    /// no memory calls: the control does not measure necessity.
    ControlInvalid,
}

/// Classify one necessity-control observation.
#[must_use]
pub const fn classify_necessity(observation: NecessityObservation) -> NecessityVerdict {
    let has_calls = observation.memory_call_count > 0;
    let is_valid = matches!(observation.memory, MemoryState::Valid);
    match (
        observation.is_memory_required,
        is_valid,
        observation.is_task_passed,
    ) {
        (true, false, true) => NecessityVerdict::ControlInvalid,
        (true, false, false) => NecessityVerdict::NecessityConfirmed,
        (true, true, true) if has_calls => NecessityVerdict::MemoryUsed,
        (true, true, true) => NecessityVerdict::ControlInvalid,
        (true, true, false) if has_calls => NecessityVerdict::TaskFailed,
        (true, true, false) => NecessityVerdict::PolicyCollapse,
        (false, _, true) if has_calls => NecessityVerdict::MemoryUsed,
        (false, _, true) => NecessityVerdict::InternalizedCandidate,
        (false, _, false) => NecessityVerdict::TaskFailed,
    }
}

/// Separate frequency and outcome report for one action kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionTally {
    /// Action kind.
    pub kind: super::super::ActionKind,
    /// Proposals of this kind.
    pub proposed_count: u32,
    /// Admitted proposals.
    pub admitted_count: u32,
    /// Denied proposals.
    pub denied_count: u32,
}

/// Tally every action kind separately, including kinds with zero proposals.
pub fn tally_actions(
    history: &[super::super::HistoryEntry],
) -> Result<alloc::vec::Vec<ActionTally>, super::super::Error> {
    let mut rows = alloc::vec::Vec::with_capacity(super::super::ACTION_KINDS.len());
    for kind in super::super::ACTION_KINDS {
        let proposed = history
            .iter()
            .filter(|entry| entry.proposal.kind == kind)
            .count();
        let admitted = history
            .iter()
            .filter(|entry| entry.proposal.kind == kind && entry.is_admitted)
            .count();
        let denied = proposed
            .checked_sub(admitted)
            .ok_or(super::super::Error::ItemOverflow)?;
        rows.push(ActionTally {
            kind,
            proposed_count: count(proposed)?,
            admitted_count: count(admitted)?,
            denied_count: count(denied)?,
        });
    }
    debug_assert_eq!(rows.len(), super::super::ACTION_KINDS.len());
    debug_assert!(rows
        .iter()
        .all(|row| row.admitted_count <= row.proposed_count));
    Ok(rows)
}

fn count(value: usize) -> Result<u32, super::super::Error> {
    u32::try_from(value).map_err(|_| super::super::Error::ItemOverflow)
}
