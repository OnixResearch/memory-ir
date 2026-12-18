//! Authorized canonical readback under fresh node and descendant admission.

pub(crate) mod content;
mod validation;

#[cfg(test)]
mod tests;

use super::model::{ContentPort, SourcePort};

/// Independently authorized node and original-source selections.
struct ReadSelection {
    node: super::flow::SourceSelection,
    source: super::flow::SourceSelection,
}

/// Exact expected raw interval of an already admitted child.
pub(crate) struct ExpectedChild<'a> {
    pub(crate) leaves: &'a [neural_stream_memory_ir_core::summary_zoom::RawLeaf],
    pub(crate) records: &'a [neural_stream_memory_ir_query_core::query::Record],
    /// Spans of exactly these leaves, in their order, that the parent already
    /// read under the same source query and verified against these leaf
    /// identities. A generated child replayed against them reads no source
    /// again, so a zoom stays within the one read per leaf it charges.
    pub(crate) spans: Option<&'a [Vec<u8>]>,
}

struct ReadContext<'a> {
    node: &'a super::flow::SourceSelection,
    source: &'a super::flow::SourceSelection,
    plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    source_plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    record: &'a neural_stream_memory_ir_query_core::query::Record,
    expected: Option<ExpectedChild<'a>>,
}

/// Inspect the admitted packed bytes and exact immutable source spans under
/// independent fresh read authority, including after authority rotation.
pub fn inspect<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    source: super::flow::SourceSelection,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + ContentPort
        + SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    inspect_verified(
        host,
        ReadSelection {
            node: super::flow::SourceSelection { request, policy },
            source,
        },
        artifact,
        None,
        |_| Ok(Vec::<u16>::new()),
    )
    .map(|(candidate, _, _)| candidate)
    .map_err(|_| super::model::Error::Unavailable)
}

/// Inspect the complete candidate while retaining only verified requested source spans.
pub(crate) fn inspect_selected<Host, Select, Selection>(
    host: &mut Host,
    node: super::flow::SourceSelection,
    source: super::flow::SourceSelection,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    select: Select,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        Vec<Vec<u8>>,
        Selection,
    ),
    super::model::Error,
>
where
    Host: super::super::admission::AdmissionPort
        + ContentPort
        + SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
    Select: FnOnce(
        &neural_stream_memory_ir_core::summary_zoom::Candidate,
    ) -> Result<Selection, super::model::Error>,
    Selection: AsRef<[u16]>,
{
    inspect_verified(host, ReadSelection { node, source }, artifact, None, select)
        .map_err(|_| super::model::Error::Unavailable)
}

/// Read a child candidate against its contiguous interval in an authoritative
/// complete parent-source page, never against model-asserted coverage.
pub(crate) fn inspect_child<Host>(
    host: &mut Host,
    node: super::flow::SourceSelection,
    source: super::flow::SourceSelection,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    expected: ExpectedChild<'_>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + ContentPort
        + SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    inspect_verified(
        host,
        ReadSelection { node, source },
        artifact,
        Some(expected),
        |_| Ok(Vec::<u16>::new()),
    )
    .map(|(candidate, _, _)| candidate)
    .map_err(|_| super::model::Error::Unavailable)
}

fn inspect_verified<Host, Select, Selection>(
    host: &mut Host,
    selection: ReadSelection,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    expected: Option<ExpectedChild<'_>>,
    select: Select,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        Vec<Vec<u8>>,
        Selection,
    ),
    super::model::Error,
>
where
    Host: super::super::admission::AdmissionPort
        + ContentPort
        + SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
    Select: FnOnce(
        &neural_stream_memory_ir_core::summary_zoom::Candidate,
    ) -> Result<Selection, super::model::Error>,
    Selection: AsRef<[u16]>,
{
    let ReadSelection { node, source } = selection;
    let plan = neural_stream_memory_ir_query_core::query::plan(node.request.clone(), node.policy)
        .map_err(|error| super::model::Error::Query(error.into()))?;
    super::flow::require_authorized_content(&plan)?;
    let source_plan =
        neural_stream_memory_ir_query_core::query::plan(source.request.clone(), source.policy)
            .map_err(|error| super::model::Error::Query(error.into()))?;
    super::flow::require_authorized_content(&source_plan)?;
    debug_assert!(
        plan.filters
            .fields
            .contains(&neural_stream_memory_ir_query_core::query::Field::Content)
    );
    debug_assert!(
        source_plan
            .filters
            .fields
            .contains(&neural_stream_memory_ir_query_core::query::Field::Provenance)
    );
    let response =
        crate::query::flow::execute_plan(host, &plan, crate::query::Source::Authoritative)
            .map_err(super::model::Error::Query)?;
    let record = response
        .page
        .records
        .iter()
        .find(|row| &row.artifact_id == artifact)
        .ok_or(super::model::Error::Content)?;
    super::super::admission::check_node(
        host,
        &source.request,
        plan.epoch,
        super::super::admission::Target {
            artifact,
            content: record.content_identity,
            is_node: true,
        },
    )?;
    if record.family
        != neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
        || record.status != neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
    {
        return Err(super::model::Error::Content);
    }
    super::super::invalidation::check(host, &plan, core::slice::from_ref(record))?;
    inspect_bound(
        host,
        ReadContext {
            node: &node,
            source: &source,
            plan: &plan,
            source_plan: &source_plan,
            record,
            expected,
        },
        select,
    )
}

fn inspect_bound<Host, Select, Selection>(
    host: &mut Host,
    read: ReadContext<'_>,
    select: Select,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        Vec<Vec<u8>>,
        Selection,
    ),
    super::model::Error,
>
where
    Host: super::super::admission::AdmissionPort
        + ContentPort
        + SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
    Select: FnOnce(
        &neural_stream_memory_ir_core::summary_zoom::Candidate,
    ) -> Result<Selection, super::model::Error>,
    Selection: AsRef<[u16]>,
{
    let ReadContext {
        node,
        source,
        plan,
        source_plan,
        record,
        expected,
    } = read;
    let authoritative_page =
        crate::query::flow::execute_plan(host, source_plan, crate::query::Source::Authoritative)
            .map_err(super::model::Error::Query)?
            .page;
    let candidate = content::verified_read(&host.read_content(plan, record)?, record)?;
    if source_plan.epoch != candidate.epoch {
        return Err(super::model::Error::Binding);
    }
    let selected_records = candidate
        .generation
        .as_ref()
        .filter(|generation| !generation.input_children.is_empty())
        .map(|generation| {
            super::source::select_bound_records(&authoritative_page, &generation.raw_artifacts)
        })
        .transpose()?;
    let verified = expected.as_ref().and_then(|expected| expected.spans);
    let records = expected.as_ref().map_or_else(
        || {
            selected_records
                .as_deref()
                .unwrap_or(&authoritative_page.records)
        },
        |expected| expected.records,
    );
    validation::candidate(
        &candidate,
        &authoritative_page,
        records,
        expected,
        selected_records.is_some(),
    )?;
    validation::allow_generated_page(&candidate, &authoritative_page)?;
    let selected = select(&candidate)?;
    let bound = validation::BoundRead {
        plan,
        source,
        record,
        records,
        candidate: &candidate,
    };
    validation::authorize(host, &bound)?;
    debug_assert_eq!(source_plan.epoch, candidate.epoch);
    let spans = super::source::inspect_spans(
        host,
        super::super::generation::BoundContext {
            node,
            source,
            parent_artifact: &record.artifact_id,
        },
        super::source::SpanSources {
            plan: source_plan,
            records,
            candidate: &candidate,
            selected: selected.as_ref(),
            verified,
        },
    )?;
    validation::recheck(host, &bound)?;
    super::super::invalidation::check_candidate(host, plan, record, records, &candidate)?;
    Ok((candidate, spans, selected))
}
