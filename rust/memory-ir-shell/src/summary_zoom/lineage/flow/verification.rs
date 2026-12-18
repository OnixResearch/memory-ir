//! Validate the selected source page and its generated input before publication.

#[derive(Clone, Copy)]
pub(super) struct ObservedRecords<'a> {
    pub(super) page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub(super) records: &'a [neural_stream_memory_ir_query_core::query::Record],
    pub(super) selected: bool,
}

impl<'a> ObservedRecords<'a> {
    pub(super) fn from_selection(
        page: &'a neural_stream_memory_ir_query_core::query::Page,
        selected: Option<&'a [neural_stream_memory_ir_query_core::query::Record]>,
    ) -> Self {
        Self {
            page,
            records: selected.unwrap_or(&page.records),
            selected: selected.is_some(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ObservedAdmission<'a> {
    pub(super) source: &'a super::SourceSelection,
    pub(super) candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub(super) plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub(super) records: ObservedRecords<'a>,
}

pub(super) fn selected_records(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<
    Option<Vec<neural_stream_memory_ir_query_core::query::Record>>,
    super::super::model::Error,
> {
    candidate
        .generation
        .as_ref()
        .filter(|generation| !generation.input_children.is_empty())
        .map(|generation| {
            super::super::source::select_bound_records(page, &generation.raw_artifacts)
        })
        .transpose()
}

pub(super) fn validate_candidate(
    request: &crate::ingestion::AdmissionRequest,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
    observed: ObservedRecords<'_>,
) -> Result<(), super::super::model::Error> {
    if observed.selected {
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            proposed,
            observed.page,
            observed.records,
            neural_stream_memory_ir_core::summary_zoom::SubsetAuthority {
                policy: request.command.policy_identity,
                authority: request.command.authority.decision_identity,
            },
        )
    } else {
        neural_stream_memory_ir_core::summary_zoom::validate(
            candidate,
            proposed,
            observed.page,
            request.command.policy_identity,
            request.command.authority.decision_identity,
        )
    }
    .map_err(super::super::model::Error::Lineage)
}

pub(super) fn verify_observed<Host>(
    host: &mut Host,
    request: &crate::ingestion::AdmissionRequest,
    intent: super::AdmissionIntent<'_>,
    admission: ObservedAdmission<'_>,
) -> Result<(), super::super::model::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::model::SourcePort
        + super::super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let ObservedAdmission {
        source,
        candidate,
        plan,
        records,
    } = admission;
    validate_candidate(request, candidate, intent.proposed, records)?;
    super::super::super::invalidation::check(host, plan, &records.page.records)?;
    super::check_derivation(host, request, source, records.records, candidate)?;
    let origin = origin_context(intent.node, request, source);
    verify_input(host, plan, candidate, records, origin)
}

fn origin_context<'a>(
    node: Option<&'a super::SourceSelection>,
    request: &'a crate::ingestion::AdmissionRequest,
    source: &'a super::SourceSelection,
) -> Option<super::super::super::generation::BoundContext<'a>> {
    node.map(|node| super::super::super::generation::BoundContext {
        node,
        source,
        parent_artifact: &request.command.artifact_id,
    })
}

pub(super) fn verify_input<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    observed: ObservedRecords<'_>,
    origin: Option<super::super::super::generation::BoundContext<'_>>,
) -> Result<(), super::super::model::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::model::SourcePort
        + super::super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if let Some(record) = &candidate.generation {
        let children =
            super::super::source::read_children_records(host, plan, observed.records, candidate)?;
        verify_generated_input(
            host,
            candidate,
            record,
            origin,
            super::super::super::generation::BoundSourceSpans {
                records: observed.records,
                spans: &children,
            },
        )?;
    } else {
        super::super::source::verify_sources(host, plan, observed.page, candidate)?;
    }
    Ok(())
}

fn verify_generated_input<Host>(
    host: &mut Host,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    record: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
    origin: Option<super::super::super::generation::BoundContext<'_>>,
    observed: super::super::super::generation::BoundSourceSpans<'_>,
) -> Result<(), super::super::model::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::model::SourcePort
        + super::super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if record.input_children.is_empty() {
        super::super::super::generation::verify_rendered(record, observed.spans)?;
    } else {
        super::super::super::generation::verify_bound_rendered(
            host,
            origin.ok_or(super::super::model::Error::Binding)?,
            candidate,
            record,
            observed,
        )?;
    }
    Ok(())
}
