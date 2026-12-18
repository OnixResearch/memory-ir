//! Authoritative complete-page validation and sensitivity-gated content reads.

/// The unchanged complete page and any original-page subset chosen by source IDs.
struct AuthorizedSelection {
    plan: neural_stream_memory_ir_query_core::query::Plan,
    page: neural_stream_memory_ir_query_core::query::Page,
    selected: Option<Vec<neural_stream_memory_ir_query_core::query::Record>>,
}

fn authorize_selection<Host>(
    host: &mut Host,
    source: &crate::summary_zoom::lineage::SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    source_artifacts: Option<&[String]>,
) -> Result<AuthorizedSelection, crate::summary_zoom::lineage::Error>
where
    Host: crate::summary_zoom::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let plan =
        neural_stream_memory_ir_query_core::query::plan(source.request.clone(), source.policy)
            .map_err(|error| crate::summary_zoom::lineage::Error::Query(error.into()))?;
    let fields = &plan.filters.fields;
    let has_content = fields.contains(&neural_stream_memory_ir_query_core::query::Field::Content);
    let has_provenance =
        fields.contains(&neural_stream_memory_ir_query_core::query::Field::Provenance);
    if !has_content || !has_provenance {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if candidate.epoch != plan.epoch {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    if candidate.authority != plan.authority_decision_identity {
        return Err(crate::summary_zoom::lineage::Error::Binding);
    }
    let page = crate::query::flow::execute_plan(host, &plan, crate::query::Source::Authoritative)
        .map_err(crate::summary_zoom::lineage::Error::Query)?
        .page;
    let selected = source_artifacts
        .map(|ids| crate::summary_zoom::lineage::source::select_bound_records(&page, ids))
        .transpose()?;
    let records = selected.as_deref().unwrap_or(&page.records);
    if selected.is_some() {
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &page,
            records,
            neural_stream_memory_ir_core::summary_zoom::SubsetAuthority {
                policy: candidate.policy,
                authority: candidate.authority,
            },
        )
    } else {
        neural_stream_memory_ir_core::summary_zoom::validate(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &page,
            candidate.policy,
            candidate.authority,
        )
    }
    .map_err(crate::summary_zoom::lineage::Error::Lineage)?;
    crate::summary_zoom::invalidation::check(host, &plan, &page.records)?;
    debug_assert!(has_content);
    debug_assert!(has_provenance);
    debug_assert_eq!(candidate.epoch, plan.epoch);
    Ok(AuthorizedSelection {
        plan,
        page,
        selected,
    })
}

/// Reject any span whose full rendered prompt cannot fit before source reads.
fn preflight_lengths(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    template: &neural_stream_memory_ir_core::summary_zoom::generation::Template,
) -> Result<(), crate::summary_zoom::lineage::Error> {
    let mut lengths_bytes = [0_u64; 64];
    let lengths = lengths_bytes
        .get_mut(..candidate.leaves.len())
        .ok_or(crate::summary_zoom::lineage::Error::Binding)?;
    for (length, leaf) in lengths.iter_mut().zip(&candidate.leaves) {
        *length = leaf
            .end_bytes
            .checked_sub(leaf.start_bytes)
            .ok_or(crate::summary_zoom::lineage::Error::Binding)?;
    }
    neural_stream_memory_ir_core::summary_zoom::generation::bounded_length(template, lengths)
        .map_err(|_| crate::summary_zoom::lineage::Error::Binding)?;
    debug_assert_eq!(lengths.len(), candidate.leaves.len());
    debug_assert!(
        lengths
            .iter()
            .all(|length| usize::try_from(*length)
                .is_ok_and(|size| size
                    <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES))
    );
    Ok(())
}

pub(super) fn admitted_children<Host>(
    host: &mut Host,
    source: &crate::summary_zoom::lineage::SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    policy: &super::SourcePolicy<'_>,
    source_artifacts: Option<&[String]>,
) -> Result<
    (
        Vec<neural_stream_memory_ir_query_core::query::Record>,
        Vec<Vec<u8>>,
    ),
    crate::summary_zoom::lineage::Error,
>
where
    Host: crate::summary_zoom::admission::AdmissionPort
        + crate::summary_zoom::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let authorized = authorize_selection(host, source, candidate, source_artifacts)?;
    let records = authorized
        .selected
        .as_deref()
        .unwrap_or(&authorized.page.records);
    let effective_sensitivity = crate::summary_zoom::admission::check(
        host,
        &source.request,
        crate::summary_zoom::admission::EpochBinding {
            node: policy.repository_parent,
            descendants: authorized.plan.epoch,
            is_prospective_node: true,
        },
        crate::summary_zoom::admission::Target {
            artifact: policy.node_artifact,
            content: candidate.content,
            is_node: true,
        },
        records,
    )?;
    crate::summary_zoom::admission::check_publication(
        host,
        effective_sensitivity,
        policy.is_declared_restricted,
        candidate.content,
    )?;
    preflight_lengths(candidate, policy.template)?;
    debug_assert_eq!(records.len(), candidate.leaves.len());
    debug_assert!(authorized.page.complete);
    let children = crate::summary_zoom::lineage::source::read_children_records(
        host,
        &authorized.plan,
        records,
        candidate,
    )?;
    Ok((
        authorized.selected.unwrap_or(authorized.page.records),
        children,
    ))
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
