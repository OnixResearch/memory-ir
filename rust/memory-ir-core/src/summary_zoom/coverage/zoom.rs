//! Pure bounded source-span paging over an immutable complete candidate manifest.

/// Maximum full-source byte read performed by the existing inspection port per leaf.
pub const SOURCE_READ_LIMIT_BYTES: u64 = 4 * 1_048_576;

/// Explicit integer limits for one request and its whole verification operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    /// Maximum spans on a page.
    pub page_items_count: u16,
    /// Maximum emitted source-span bytes on a page.
    pub page_bytes: u64,
    /// Maximum full-source bytes the inspection may request across all descendants.
    pub total_work_bytes: u64,
}

/// Previous page boundary. The shell binds this to the full scope and principal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cursor {
    /// Content identity of the complete serialized request and prior boundary.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Zero-based index following the prior page.
    pub next_index: u16,
    /// Exact prior leaf, not just its position.
    pub last_leaf: super::super::RawLeaf,
}

/// One bounded deterministic page plan, not an authorization decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Indices into the exact candidate manifest.
    pub indices: alloc::vec::Vec<u16>,
    /// Total selected source span bytes.
    pub page_bytes: u64,
    /// Maximum source-read bytes charged for complete inspection.
    pub verification_work_bytes: u64,
    /// Next boundary if an additional leaf remains.
    pub next_index: Option<u16>,
}

impl AsRef<[u16]> for Plan {
    fn as_ref(&self) -> &[u16] {
        &self.indices
    }
}

/// Fail-closed planning error; the shell renders every failure as coarse unavailability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Limits do not bound the full operation or a single span, or a leaf ends
    /// past [`SOURCE_READ_LIMIT_BYTES`].
    Bounds,
    /// Candidate or cursor is not the complete bound manifest.
    Binding,
}

/// Plan a page without reading source bytes or trusting a cursor as authority.
/// Every leaf, on this page or a later one, must end within the inspection
/// port's per-leaf read of [`SOURCE_READ_LIMIT_BYTES`].
pub fn plan(
    candidate: &super::super::Candidate,
    bounds: Bounds,
    prior: Option<&Cursor>,
) -> Result<Plan, Error> {
    super::super::validate_structure(candidate).map_err(|_| Error::Binding)?;
    if candidate
        .leaves
        .iter()
        .any(|leaf| leaf.end_bytes > SOURCE_READ_LIMIT_BYTES)
    {
        return Err(Error::Bounds);
    }
    let count = u16::try_from(candidate.leaves.len()).map_err(|_| Error::Bounds)?;
    let verification_work_bytes = u64::from(count)
        .checked_mul(SOURCE_READ_LIMIT_BYTES)
        .ok_or(Error::Bounds)?;
    let is_shape_valid = bounds.page_items_count > 0 && bounds.page_bytes > 0;
    let is_work_valid = bounds.total_work_bytes >= verification_work_bytes
        && bounds.page_bytes <= bounds.total_work_bytes;
    if !is_shape_valid || !is_work_valid {
        return Err(Error::Bounds);
    }
    debug_assert!(count > 0);
    debug_assert!(verification_work_bytes <= bounds.total_work_bytes);
    let start = if let Some(cursor) = prior {
        let last = cursor.next_index.checked_sub(1).ok_or(Error::Binding)?;
        if cursor.next_index >= count
            || candidate.leaves.get(usize::from(last)) != Some(&cursor.last_leaf)
        {
            return Err(Error::Binding);
        }
        cursor.next_index
    } else {
        0
    };
    let mut indices =
        alloc::vec::Vec::with_capacity(usize::from(bounds.page_items_count.min(count)));
    let mut page_bytes = 0u64;
    for index in start..count {
        if indices.len() >= usize::from(bounds.page_items_count) {
            break;
        }
        let leaf = &candidate.leaves[usize::from(index)];
        let span_bytes = leaf
            .end_bytes
            .checked_sub(leaf.start_bytes)
            .ok_or(Error::Binding)?;
        let next_bytes = page_bytes.checked_add(span_bytes).ok_or(Error::Bounds)?;
        if next_bytes > bounds.page_bytes {
            break;
        }
        indices.push(index);
        page_bytes = next_bytes;
    }
    if indices.is_empty() {
        return Err(Error::Bounds);
    }
    let next_index = start
        .checked_add(u16::try_from(indices.len()).map_err(|_| Error::Bounds)?)
        .ok_or(Error::Bounds)?;
    Ok(Plan {
        indices,
        page_bytes,
        verification_work_bytes,
        next_index: (next_index < count).then_some(next_index),
    })
}
