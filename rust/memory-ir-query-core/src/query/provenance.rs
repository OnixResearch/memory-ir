/// Most recorded dependency edges accepted for one record.
pub const MAX_PROVENANCE_EDGES: usize = 256;

/// Recorded dependency edges that end at one returned record, read from the
/// queried epoch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Provenance {
    /// Returned record.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Every recorded dependency edge whose target is that record: its inputs,
    /// supports, contradictions, and supersessions, declared or inferred.
    pub edges: alloc::vec::Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
}

/// Validate the provenance an adapter read for one page and return it with
/// each record's edges in canonical order.
///
/// The plan must request [`super::Field::Provenance`], which its authority
/// already permits. The plan must bind no absent epoch, policy, filters,
/// ordering, or prior-boundary identity ([`super::Error::MissingIdentity`]),
/// and a continuation it resumes must name itself and bind the plan's own
/// epoch, policy, filters, and ordering ([`super::Error::StaleContinuation`]),
/// as planning requires. The page must come from the plan, and the read must
/// carry the same binding, so its edges come from the queried epoch. The page
/// must name each record once ([`super::Error::DuplicateRecord`]), as
/// [`super::scan`] returns it, and there must be one entry per returned
/// record, in page order. Each entry's edges must end at that record, must
/// not start there, must not repeat, and must number at most
/// [`MAX_PROVENANCE_EDGES`].
///
/// An edge names its source by identity only. Sources are not checked against
/// the plan's scope, sensitivity ceiling, families, or statuses, just as a
/// page's exclusions name records the plan excluded; a caller that needs a
/// source's content reads it through a plan that authorizes it.
pub fn provenance(
    plan: &super::model::Plan,
    page: &super::model::Page,
    binding: &super::model::Binding,
    observed: alloc::vec::Vec<Provenance>,
) -> Result<alloc::vec::Vec<Provenance>, super::issue::Error> {
    if !plan
        .filters
        .fields
        .contains(&super::model::Field::Provenance)
    {
        return Err(super::issue::Error::ProvenanceNotRequested);
    }
    let expected = super::model::Binding::from_plan(plan);
    if super::planning::has_absent_identity(&expected) {
        return Err(super::issue::Error::MissingIdentity);
    }
    if !super::planning::is_continuation_bound(plan) {
        return Err(super::issue::Error::StaleContinuation);
    }
    if page.binding != expected || *binding != expected {
        return Err(super::issue::Error::StaleProvenance);
    }
    let mut returned = alloc::collections::BTreeSet::new();
    if !page
        .records
        .iter()
        .all(|record| returned.insert(&record.artifact_id))
    {
        return Err(super::issue::Error::DuplicateRecord);
    }
    let is_page_named = observed.len() == page.records.len()
        && observed
            .iter()
            .zip(&page.records)
            .all(|(entry, record)| entry.artifact_id == record.artifact_id);
    if !is_page_named {
        return Err(super::issue::Error::ProvenanceMismatch);
    }
    observed.into_iter().map(canonical).collect()
}

fn canonical(mut entry: Provenance) -> Result<Provenance, super::issue::Error> {
    if entry.edges.len() > MAX_PROVENANCE_EDGES {
        return Err(super::issue::Error::ProvenanceLimitExceeded);
    }
    let mut edges = alloc::collections::BTreeSet::new();
    for edge in &entry.edges {
        let is_into_record = edge.target == entry.artifact_id && edge.source != entry.artifact_id;
        if !is_into_record || !edges.insert(edge) {
            return Err(super::issue::Error::InvalidProvenance);
        }
    }
    entry.edges.sort();
    debug_assert!(entry.edges.windows(2).all(|pair| pair[0] < pair[1]));
    Ok(entry)
}
