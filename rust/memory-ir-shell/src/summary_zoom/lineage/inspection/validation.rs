//! Candidate subset validation and independently refreshed read authority.

pub(super) struct BoundRead<'a> {
    pub(super) plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub(super) source: &'a super::super::flow::SourceSelection,
    pub(super) record: &'a neural_stream_memory_ir_query_core::query::Record,
    pub(super) records: &'a [neural_stream_memory_ir_query_core::query::Record],
    pub(super) candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
}

fn subset(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> Result<(), super::super::model::Error> {
    neural_stream_memory_ir_core::summary_zoom::validate_subset(
        candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        page,
        records,
        neural_stream_memory_ir_core::summary_zoom::SubsetAuthority {
            policy: candidate.policy,
            authority: candidate.authority,
        },
    )
    .map_err(super::super::model::Error::Lineage)
}

pub(super) fn candidate(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    expected: Option<super::ExpectedChild<'_>>,
    has_selected_records: bool,
) -> Result<(), super::super::model::Error> {
    if let Some(expected) = expected {
        if candidate.leaves != expected.leaves {
            return Err(super::super::model::Error::Binding);
        }
        return subset(candidate, page, expected.records);
    }
    if has_selected_records {
        return subset(candidate, page, records);
    }
    neural_stream_memory_ir_core::summary_zoom::validate(
        candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        page,
        candidate.policy,
        candidate.authority,
    )
    .map_err(super::super::model::Error::Lineage)
}

pub(super) fn allow_generated_page(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<(), super::super::model::Error> {
    if candidate
        .generation
        .as_ref()
        .is_some_and(|generation| !generation.input_children.is_empty())
        && page.exclusions.iter().any(|exclusion| {
            !matches!(
                exclusion.reason,
                neural_stream_memory_ir_query_core::query::ExclusionReason::Family
                    | neural_stream_memory_ir_query_core::query::ExclusionReason::Time
            )
        })
    {
        return Err(super::super::model::Error::Unavailable);
    }
    Ok(())
}

fn check_authority<Host: super::super::super::admission::AdmissionPort>(
    host: &mut Host,
    bound: &BoundRead<'_>,
) -> Result<neural_stream_memory_ir_contracts_core::Sensitivity, super::super::model::Error> {
    super::super::super::admission::check(
        host,
        &bound.source.request,
        super::super::super::admission::EpochBinding {
            node: bound.plan.epoch,
            descendants: bound.candidate.epoch,
            is_prospective_node: false,
        },
        super::super::super::admission::Target {
            artifact: &bound.record.artifact_id,
            content: bound.candidate.content,
            is_node: true,
        },
        bound.records,
    )
}

pub(super) fn authorize<Host>(
    host: &mut Host,
    bound: &BoundRead<'_>,
) -> Result<(), super::super::model::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::super::invalidation::GraphPort,
{
    super::super::super::invalidation::check_candidate(
        host,
        bound.plan,
        bound.record,
        bound.records,
        bound.candidate,
    )?;
    let effective_sensitivity = check_authority(host, bound)?;
    if bound.record.sensitivity < effective_sensitivity {
        return Err(super::super::model::Error::Unavailable);
    }
    debug_assert!(bound.record.sensitivity >= effective_sensitivity);
    debug_assert_eq!(bound.candidate.leaves.len(), bound.records.len());
    Ok(())
}

pub(super) fn recheck<Host: super::super::super::admission::AdmissionPort>(
    host: &mut Host,
    bound: &BoundRead<'_>,
) -> Result<(), super::super::model::Error> {
    check_authority(host, bound).map(|_| ())
}

#[cfg(test)]
mod tests;
