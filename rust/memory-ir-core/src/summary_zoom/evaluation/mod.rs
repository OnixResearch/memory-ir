//! Deterministic adjacent-pair hierarchy shape; no model or authority claims.

#[path = "oracle.rs"]
mod oracle;
pub use oracle::{resolve, Claim, Resolution};
#[path = "accounting.rs"]
mod accounting;
pub use accounting::{Budget, BudgetError};

/// A completely observed model response's finish reason, never an HTTP
/// transport failure or a missing physical usage observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelCompletion {
    /// Complete output may enter independent answer or candidate validation.
    Stop,
    /// The output limit was reached; partial bytes cannot enter validation.
    Length,
}

/// A length-stop is scored as an unsuccessful arm, never as an accepted
/// candidate or an ordinary authorized unavailable answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CandidateDisposition {
    /// Further admission and answer checks are permitted for complete output.
    Validate,
    /// No output is admitted; controls do not pass merely because unavailable.
    Incorrect {
        /// True only for a non-control row; a length-stopped control fails.
        control_pass: bool,
    },
}

impl ModelCompletion {
    /// The same no-output decision applies to generated summaries and answers.
    #[must_use]
    pub const fn disposition(self, is_control: bool) -> CandidateDisposition {
        if matches!(self, Self::Stop) {
            CandidateDisposition::Validate
        } else {
            CandidateDisposition::Incorrect {
                control_pass: !is_control,
            }
        }
    }
}

/// A pair of existing nodes at one level and its exact raw-leaf interval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Merge {
    /// Zero-based index of the left node at this level.
    pub left: u8,
    /// Zero-based index of the right node at this level.
    pub right: u8,
    /// First covered raw leaf index.
    pub first_leaf: u8,
    /// Last covered raw leaf index, inclusive.
    pub last_leaf: u8,
}

/// The complete fixed tree including promoted, unchanged odd children.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Each inner vector holds only actual two-child model calls, bottom-up.
    pub levels: alloc::vec::Vec<alloc::vec::Vec<Merge>>,
    /// First raw leaf exposed by the fixed zoom.
    pub zoom_first_leaf: u8,
    /// Last raw leaf exposed by the fixed zoom.
    pub zoom_last_leaf: u8,
}

/// Missing/oversized leaves or excess depth cannot enter model execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The case does not have between one and eight eligible leaves.
    Leaves,
    /// More than three pair-merge levels would be required.
    Depth,
    /// Authoritative records cannot form one bijective source roster.
    Membership,
}

/// One independently observed authoritative query record and source time.
pub struct Chronology<'a> {
    /// Exact source artifact from the complete query page.
    pub artifact: &'a str,
    /// Canonical source payload content.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently observed recorded minute.
    pub recorded_minute: i64,
    /// Authoritative world-valid minute.
    pub valid_minute: i64,
}

/// Borrowed-index permutation; no query page or cursor is mutated to
/// masquerade as chronological repository ordering.
pub fn chronological_indices(records: &[Chronology<'_>]) -> Result<alloc::vec::Vec<u16>, Error> {
    if records.is_empty() || records.len() > 64 {
        return Err(Error::Membership);
    }
    debug_assert!(records.len() <= 64);
    for (index, record) in records.iter().enumerate() {
        if record.artifact.is_empty()
            || record.content.digest_bytes() == [0; 32]
            || records[..index]
                .iter()
                .any(|earlier| earlier.artifact == record.artifact)
        {
            return Err(Error::Membership);
        }
    }
    let mut order = alloc::vec::Vec::with_capacity(records.len());
    for index in 0..records.len() {
        order.push(u16::try_from(index).map_err(|_| Error::Membership)?);
    }
    debug_assert_eq!(order.len(), records.len());
    order.sort_by(|left, right| {
        let a = &records[usize::from(*left)];
        let b = &records[usize::from(*right)];
        (a.recorded_minute, a.valid_minute, a.content, a.artifact).cmp(&(
            b.recorded_minute,
            b.valid_minute,
            b.content,
            b.artifact,
        ))
    });
    Ok(order)
}

/// Pair adjacent nodes and promote an unmatched node without a model call.
pub fn plan(eligible_leaf_count: u8) -> Result<Plan, Error> {
    if eligible_leaf_count == 0 || eligible_leaf_count > 8 {
        return Err(Error::Leaves);
    }
    let mut current = alloc::vec::Vec::with_capacity(usize::from(eligible_leaf_count));
    for index in 0..eligible_leaf_count {
        current.push((index, index));
    }
    let zoom_first_leaf = eligible_leaf_count.saturating_sub(1) & !1;
    let zoom_last_leaf = eligible_leaf_count.saturating_sub(1);
    let mut levels = alloc::vec::Vec::with_capacity(3);
    while current.len() > 1 {
        if levels.len() == 3 {
            return Err(Error::Depth);
        }
        let mut next = alloc::vec::Vec::with_capacity(current.len().div_ceil(2));
        let mut merges = alloc::vec::Vec::with_capacity(current.len() / 2);
        for index in (0..current.len()).step_by(2) {
            if let Some(right) = current.get(index.saturating_add(1)) {
                let (first_leaf, _) = current[index];
                let (_, last_leaf) = *right;
                merges.push(Merge {
                    left: u8::try_from(index).map_err(|_| Error::Leaves)?,
                    right: u8::try_from(index.saturating_add(1)).map_err(|_| Error::Leaves)?,
                    first_leaf,
                    last_leaf,
                });
                next.push((first_leaf, last_leaf));
            } else {
                next.push(current[index]);
            }
        }
        levels.push(merges);
        current = next;
    }
    debug_assert_eq!(current, [(0, eligible_leaf_count.saturating_sub(1))]);
    Ok(Plan {
        levels,
        zoom_first_leaf,
        zoom_last_leaf,
    })
}
