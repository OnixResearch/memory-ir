/// Select one stable page from explicit bounded adapter records.
///
/// The page does not depend on the order in which the adapter enumerated the
/// records: returned records are ordered by content identity, then artifact
/// identity, each with its available field classes in field-class order, and
/// exclusions are ordered by artifact identity.
///
/// A record's valid-time window is half-open, like the query's: an empty
/// window overlaps no query window and is excluded for time.
///
/// The plan's fields are public, so before it reads a record scan refuses
/// five things [`super::plan`] refuses: an absent identity in the page
/// binding, a zero or over-total page bound, an empty or reversed valid-time
/// window, an empty filter set, and a continuation that names no identity or
/// binds another epoch, policy, filters, or ordering. The bounds, window,
/// filter sets, and continuation carry planning's errors, in planning's
/// order; any absent binding identity is [`super::Error::MissingIdentity`].
/// The plan's other facts, such as its scan limit, are used as planned.
///
/// # Errors
///
/// [`super::Error::MissingIdentity`] when the plan binds an absent epoch,
/// policy, filters, ordering, or prior-boundary identity, or a record's
/// content identity is absent, [`super::Error::InvalidBounds`] when the
/// plan's page bound is zero or exceeds its total bound,
/// [`super::Error::InvalidTime`] when the plan's valid-time window is empty
/// or reversed, or a record's window runs backward,
/// [`super::Error::InvalidFilters`] when the plan names no family, status, or
/// field class, [`super::Error::StaleContinuation`] when the plan's
/// continuation names no identity or binds another epoch, policy, filters, or
/// ordering, [`super::Error::ScanLimitExceeded`] when the adapter returned
/// more records than the plan's bounded scan accepts, and
/// [`super::Error::DuplicateRecord`] when two records share an artifact
/// identity or a record repeats a field class.
pub fn scan(
    plan: &super::model::Plan,
    records: alloc::vec::Vec<super::model::Record>,
) -> Result<super::model::Page, super::issue::Error> {
    let binding = super::model::Binding::from_plan(plan);
    if super::planning::has_absent_identity(&binding) {
        return Err(super::issue::Error::MissingIdentity);
    }
    validate_plan(plan)?;
    validate_records(plan, &records)?;
    let mut eligible = alloc::vec::Vec::with_capacity(records.len());
    let mut exclusions = alloc::vec::Vec::with_capacity(records.len());
    for record in records {
        if let Some(reason) = exclusion_reason(plan, &record) {
            exclusions.push(super::model::Exclusion {
                artifact_id: record.artifact_id,
                reason,
            });
        } else {
            eligible.push(record);
        }
    }
    eligible.sort_by_key(stable_key);
    exclusions.sort_unstable_by(|left, right| left.artifact_id.cmp(&right.artifact_id));
    let eligible_items = item_count(eligible.len())?;
    let selected_items = core::cmp::min(
        usize::from(plan.bounds.page_items),
        usize::try_from(plan.bounds.total_items).map_err(|_| super::issue::Error::InvalidBounds)?,
    );
    let is_truncated = eligible.len() > selected_items;
    let mut selected: alloc::vec::Vec<_> = eligible.into_iter().take(selected_items).collect();
    for record in &mut selected {
        record.available_fields.sort_unstable();
    }
    let continuation = continuation(plan, &selected, is_truncated);
    debug_assert!(selected.len() <= usize::from(plan.bounds.page_items));
    debug_assert_eq!(continuation.is_some(), is_truncated && !selected.is_empty());
    debug_assert!(exclusions
        .windows(2)
        .all(|pair| pair[0].artifact_id < pair[1].artifact_id));
    Ok(super::model::Page {
        binding,
        records: selected,
        exclusions,
        eligible_items,
        truncated: is_truncated,
        complete: !is_truncated,
        continuation,
    })
}

/// Refuse the bounds, valid-time window, empty filter sets, and stale
/// continuation that planning refuses, with the same errors and in the same
/// order: a plan's fields are public, and selection relies on them.
pub(super) fn validate_plan(plan: &super::model::Plan) -> Result<(), super::issue::Error> {
    let bounds = plan.bounds;
    if bounds.page_items == 0 || u32::from(bounds.page_items) > bounds.total_items {
        return Err(super::issue::Error::InvalidBounds);
    }
    let window = plan.filters.valid_time;
    let is_window_valid = window
        .from
        .zip(window.until)
        .is_none_or(|(from, until)| from < until);
    if !is_window_valid {
        return Err(super::issue::Error::InvalidTime);
    }
    let filters = &plan.filters;
    if filters.families.is_empty() || filters.statuses.is_empty() || filters.fields.is_empty() {
        return Err(super::issue::Error::InvalidFilters);
    }
    if !super::planning::is_continuation_bound(plan) {
        return Err(super::issue::Error::StaleContinuation);
    }
    debug_assert!(bounds.total_items > 0);
    Ok(())
}

pub(super) fn validate_records(
    plan: &super::model::Plan,
    records: &[super::model::Record],
) -> Result<(), super::issue::Error> {
    let record_items = item_count(records.len())?;
    if record_items > plan.max_scan_items {
        return Err(super::issue::Error::ScanLimitExceeded);
    }
    let mut artifacts = alloc::collections::BTreeSet::new();
    for record in records {
        if super::planning::is_zero(record.content_identity) {
            return Err(super::issue::Error::MissingIdentity);
        }
        if !artifacts.insert(record.artifact_id.clone()) {
            return Err(super::issue::Error::DuplicateRecord);
        }
        let mut fields = alloc::collections::BTreeSet::new();
        if !record
            .available_fields
            .iter()
            .all(|field| fields.insert(*field))
        {
            return Err(super::issue::Error::DuplicateRecord);
        }
    }
    if records
        .iter()
        .any(|record| record.valid_time.validate_valid_time().is_err())
    {
        return Err(super::issue::Error::InvalidTime);
    }
    debug_assert!(record_items <= plan.max_scan_items);
    debug_assert_eq!(artifacts.len(), records.len());
    Ok(())
}

pub(super) fn exclusion_reason(
    plan: &super::model::Plan,
    record: &super::model::Record,
) -> Option<super::model::ExclusionReason> {
    debug_assert!(plan.bounds.page_items > 0);
    debug_assert!(!plan.filters.fields.is_empty());
    if !plan.filters.families.contains(&record.family) {
        return Some(super::model::ExclusionReason::Family);
    }
    if plan.filters.scope != record.scope {
        return Some(super::model::ExclusionReason::Scope);
    }
    if !time_overlaps(plan.filters.valid_time, record.valid_time) {
        return Some(super::model::ExclusionReason::Time);
    }
    if !plan.filters.statuses.contains(&record.status) {
        return Some(super::model::ExclusionReason::Status);
    }
    if record.sensitivity > plan.filters.sensitivity_ceiling {
        return Some(super::model::ExclusionReason::Sensitivity);
    }
    if !plan
        .filters
        .fields
        .iter()
        .all(|field| record.available_fields.contains(field))
    {
        return Some(super::model::ExclusionReason::FieldUnavailable);
    }
    if is_before_boundary(plan, record) {
        return Some(super::model::ExclusionReason::PriorBoundary);
    }
    None
}

/// Whether a record's half-open valid-time window shares an instant with the
/// query's, which `validate_plan` has refused when empty or reversed. An empty
/// record window contains no instant, so it overlaps no query window.
pub(super) const fn time_overlaps(
    query: neural_stream_memory_ir_contracts_core::ValidTime,
    record: neural_stream_memory_ir_contracts_core::ValidTime,
) -> bool {
    let is_record_nonempty = match (record.from, record.until) {
        (Some(start), Some(end)) => start < end,
        _ => true,
    };
    let is_after_query_start = match (query.from, record.until) {
        (Some(start), Some(end)) => end > start,
        _ => true,
    };
    let is_before_query_end = match (record.from, query.until) {
        (Some(start), Some(end)) => start < end,
        _ => true,
    };
    is_record_nonempty && is_after_query_start && is_before_query_end
}

pub(super) fn is_before_boundary(plan: &super::model::Plan, record: &super::model::Record) -> bool {
    let Some(boundary) = &plan.continuation else {
        return false;
    };
    stable_key(record)
        <= (
            boundary.last_content_identity,
            boundary.last_artifact_id.clone(),
        )
}

pub(super) fn stable_key(
    record: &super::model::Record,
) -> (
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    neural_stream_memory_ir_contracts_core::ArtifactId,
) {
    (record.content_identity, record.artifact_id.clone())
}

pub(super) fn continuation(
    plan: &super::model::Plan,
    selected: &[super::model::Record],
    is_truncated: bool,
) -> Option<super::model::ContinuationDraft> {
    if !is_truncated {
        return None;
    }
    selected.last().map(|last| super::model::ContinuationDraft {
        epoch: plan.epoch,
        policy_identity: plan.policy_identity,
        filters_identity: plan.filters.identity,
        ordering_identity: plan.ordering_identity,
        last_content_identity: last.content_identity,
        last_artifact_id: last.artifact_id.clone(),
    })
}

pub(super) fn item_count(value: usize) -> Result<u32, super::issue::Error> {
    u32::try_from(value).map_err(|_| super::issue::Error::ScanLimitExceeded)
}
