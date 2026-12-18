/// Metadata-only source-read authorization for one accepted page.
/// No source span is inspected until this bounded selection is complete.
pub struct Prepared<'a> {
    pub(super) base: &'a crate::summary_zoom::Plan,
    pub(super) bounds: super::Bounds,
    pub(super) work_count: u32,
    pub(super) selected_indices: alloc::vec::Vec<u32>,
    pub(super) decisions: alloc::vec::Vec<Decision>,
    pub(super) query_exclusions: alloc::vec::Vec<super::Exclusion>,
    pub(super) is_truncated: bool,
}

pub(super) enum Decision {
    Selected(u32),
    Excluded(super::Exclusion),
}

impl Prepared<'_> {
    /// Indices into the query page, ordered by chronology and stable identity.
    /// Only these metadata-eligible records need source inspection.
    #[must_use]
    pub fn selected_indices(&self) -> &[u32] {
        self.selected_indices.as_slice()
    }
}

struct Selection<'a> {
    selected_indices: alloc::vec::Vec<u32>,
    decisions: alloc::vec::Vec<Decision>,
    covered: alloc::vec::Vec<&'a neural_stream_memory_ir_contracts_core::ArtifactId>,
    tokens: u32,
    work_count: u32,
    is_truncated: bool,
}

fn validate_bounds(
    base: &crate::summary_zoom::Plan,
    bounds: super::Bounds,
) -> Result<u32, super::Error> {
    if bounds.fanout_count < 2 || bounds.fanout_count > 64 || bounds.depth_count > 16 {
        return Err(super::Error::Bounds);
    }
    if bounds.leaf_count == 0 || bounds.total_work_count == 0 || bounds.context_tokens == 0 {
        return Err(super::Error::Bounds);
    }
    let input_count = u32::try_from(base.query_records.len()).map_err(|_| super::Error::Bounds)?;
    if bounds.total_work_count < input_count {
        return Err(super::Error::Bounds);
    }
    Ok(input_count)
}

/// The plan copies these identities and uses record content as leaf sources.
fn validate_base(base: &crate::summary_zoom::Plan) -> Result<(), super::Error> {
    let query = &base.query;
    let identities = [
        base.epoch.content_identity(),
        query.principal_identity,
        query.policy_identity,
        query.authority_decision_identity,
    ];
    let is_identity_absent = identities
        .iter()
        .chain(
            base.query_records
                .iter()
                .map(|record| &record.content_identity),
        )
        .any(|identity| identity.digest_bytes() == [0; 32]);
    if is_identity_absent || base.epoch != query.epoch {
        return Err(super::Error::Input);
    }
    Ok(())
}

/// Records, selections and dependency rows are found by artifact, so a repeat
/// would let whichever comes first decide the read set. A query exclusion
/// accounts once for a scanned artifact that the page did not return.
fn validate_selection(base: &crate::summary_zoom::Plan) -> Result<(), super::Error> {
    let mut scanned = alloc::collections::BTreeSet::new();
    let is_scan_unique = base
        .query_records
        .iter()
        .map(|record| &record.artifact_id)
        .chain(base.query_exclusions.iter().map(|item| &item.artifact_id))
        .all(|artifact| scanned.insert(artifact));
    if !is_scan_unique {
        return Err(super::Error::Input);
    }
    let mut selected = alloc::collections::BTreeSet::new();
    if !base
        .image
        .selected
        .iter()
        .all(|item| selected.insert(&item.artifact_id))
    {
        return Err(super::Error::Input);
    }
    let mut rows = alloc::collections::BTreeSet::new();
    if !base
        .selected_dependencies
        .iter()
        .all(|(artifact, _)| rows.insert(artifact))
    {
        return Err(super::Error::Dependency);
    }
    Ok(())
}

fn query_exclusions(base: &crate::summary_zoom::Plan) -> alloc::vec::Vec<super::Exclusion> {
    let mut exclusions = alloc::vec::Vec::with_capacity(
        base.query_exclusions
            .len()
            .saturating_add(base.query_records.len()),
    );
    for excluded in &base.query_exclusions {
        exclusions.push(super::Exclusion {
            artifact: excluded.artifact_id.clone(),
            reason: super::Reason::Query,
            chronology: None,
        });
    }
    exclusions
}

fn ordered_indices(base: &crate::summary_zoom::Plan) -> alloc::vec::Vec<usize> {
    let mut order: alloc::vec::Vec<usize> = (0..base.query_records.len()).collect();
    order.sort_by(|left, right| {
        let a = &base.query_records[*left];
        let b = &base.query_records[*right];
        (a.valid_time.from, a.content_identity, &a.artifact_id).cmp(&(
            b.valid_time.from,
            b.content_identity,
            &b.artifact_id,
        ))
    });
    order
}

fn reserve_read<'a>(
    mut selection: Selection<'a>,
    record: &'a neural_stream_memory_ir_query_core::query::Record,
    index: usize,
    context_tokens: u32,
    bounds: super::Bounds,
) -> Result<Selection<'a>, super::Error> {
    debug_assert_eq!(selection.selected_indices.len(), selection.covered.len());
    debug_assert!(selection.work_count <= bounds.total_work_count);
    let next_tokens = selection
        .tokens
        .checked_add(context_tokens)
        .ok_or(super::Error::Bounds)?;
    if selection.selected_indices.len() >= usize::from(bounds.leaf_count)
        || next_tokens > bounds.context_tokens
        || selection.work_count >= bounds.total_work_count
    {
        selection
            .decisions
            .push(Decision::Excluded(super::Exclusion {
                artifact: record.artifact_id.clone(),
                reason: super::Reason::Truncated,
                chronology: record.valid_time.from,
            }));
        selection.is_truncated = true;
        return Ok(selection);
    }
    let index = u32::try_from(index).map_err(|_| super::Error::Bounds)?;
    selection.selected_indices.push(index);
    selection.decisions.push(Decision::Selected(index));
    selection.covered.push(&record.artifact_id);
    selection.tokens = next_tokens;
    selection.work_count = selection.work_count.saturating_add(1);
    Ok(selection)
}

fn consider<'a>(
    base: &'a crate::summary_zoom::Plan,
    index: usize,
    bounds: super::Bounds,
    mut selection: Selection<'a>,
) -> Result<Selection<'a>, super::Error> {
    debug_assert_eq!(selection.selected_indices.len(), selection.covered.len());
    debug_assert!(selection.work_count <= bounds.total_work_count);
    let record = &base.query_records[index];
    let chronology = record.valid_time.from;
    let Some(selected) = base
        .image
        .selected
        .iter()
        .find(|item| item.artifact_id == record.artifact_id)
    else {
        selection
            .decisions
            .push(Decision::Excluded(super::Exclusion {
                artifact: record.artifact_id.clone(),
                reason: super::Reason::Image,
                chronology,
            }));
        return Ok(selection);
    };
    if selected.content_identity != record.content_identity {
        return Err(super::Error::Input);
    }
    if chronology.is_none() {
        selection
            .decisions
            .push(Decision::Excluded(super::Exclusion {
                artifact: record.artifact_id.clone(),
                reason: super::Reason::Unavailable,
                chronology,
            }));
        return Ok(selection);
    }
    let dependencies = base
        .selected_dependencies
        .iter()
        .find(|(artifact, _)| artifact == &record.artifact_id)
        .ok_or(super::Error::Dependency)?;
    if dependencies
        .1
        .iter()
        .any(|dependency| !selection.covered.contains(&dependency))
    {
        selection
            .decisions
            .push(Decision::Excluded(super::Exclusion {
                artifact: record.artifact_id.clone(),
                reason: super::Reason::Truncated,
                chronology,
            }));
        selection.is_truncated = true;
        return Ok(selection);
    }
    reserve_read(selection, record, index, selected.context_tokens, bounds)
}

/// Select a dependency-closed, chronologically bounded read set before source I/O.
/// The base plan's epoch must be its query's, and its epoch, principal, policy,
/// authority and record content identities must be present. Each artifact
/// appears at most once among the page records and query exclusions and has at
/// most one image selection and one dependency row, and a record is covered
/// only under the image selection admitted for its exact content.
pub fn prepare(
    base: &crate::summary_zoom::Plan,
    bounds: super::Bounds,
) -> Result<Prepared<'_>, super::Error> {
    let input_count = validate_bounds(base, bounds)?;
    validate_base(base)?;
    validate_selection(base)?;
    let reserved_leaf_items = usize::from(bounds.leaf_count).min(base.query_records.len());
    let query_exclusions = query_exclusions(base);
    let mut selection = Selection {
        selected_indices: alloc::vec::Vec::with_capacity(reserved_leaf_items),
        decisions: alloc::vec::Vec::with_capacity(base.query_records.len()),
        covered: alloc::vec::Vec::with_capacity(reserved_leaf_items),
        tokens: 0,
        work_count: input_count,
        is_truncated: false,
    };
    for index in ordered_indices(base) {
        selection = consider(base, index, bounds, selection)?;
    }
    debug_assert_eq!(selection.selected_indices.len(), selection.covered.len());
    debug_assert_eq!(selection.decisions.len(), base.query_records.len());
    debug_assert!(selection.tokens <= bounds.context_tokens);
    Ok(Prepared {
        base,
        bounds,
        work_count: selection.work_count,
        selected_indices: selection.selected_indices,
        decisions: selection.decisions,
        query_exclusions,
        is_truncated: selection.is_truncated,
    })
}
