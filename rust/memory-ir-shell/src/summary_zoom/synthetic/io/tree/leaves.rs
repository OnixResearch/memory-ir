use super::*;

pub(crate) fn descriptor(
    node: &Node,
    start: usize,
    eligible: &[&super::super::cases::Source],
) -> Result<neural_stream_memory_ir_core::summary_zoom::generation::InputChild, &'static str> {
    match &node.kind {
        Kind::Raw(index) => {
            let source = eligible.get(*index).ok_or("raw child index")?;
            Ok(
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                    artifact: source.id.clone(),
                    leaf: u16::try_from(
                        node.first
                            .checked_sub(start)
                            .ok_or("raw child before interval")?,
                    )
                    .map_err(|_| "raw leaf index")?,
                    recorded_minute: source.recorded_minute,
                    valid_minute: source.valid_minute,
                },
            )
        }
        Kind::Summary {
            artifact,
            epoch,
            candidate,
        } => Ok(
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
                artifact: artifact.as_str().to_owned(),
                node_epoch: *epoch,
                content: candidate.content,
                manifest: candidate.manifest,
                first_leaf: u16::try_from(
                    node.first
                        .checked_sub(start)
                        .ok_or("summary before interval")?,
                )
                .map_err(|_| "first source index")?,
                last_leaf: u16::try_from(
                    node.last
                        .checked_sub(start)
                        .ok_or("summary before interval")?,
                )
                .map_err(|_| "last source index")?,
            },
        ),
    }
}

#[derive(PartialEq)]
struct FrozenBinding<'a> {
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    bytes: &'a [u8],
    artifact: &'a str,
    valid_minute: Option<i64>,
}

impl<'a> FrozenBinding<'a> {
    fn persisted(
        observed: &'a super::super::super::SourceObservation<'_>,
        record: &'a neural_stream_memory_ir_query_core::query::Record,
    ) -> Self {
        Self {
            epoch: observed.epoch,
            content: observed.content_identity,
            bytes: observed.bytes,
            artifact: record.artifact_id.as_str(),
            valid_minute: record.valid_time.from,
        }
    }

    fn cohort(
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
        source: &'a super::super::cases::Source,
    ) -> Self {
        Self {
            epoch: plan.epoch,
            content: record.content_identity,
            bytes: &source.bytes,
            artifact: &source.id,
            valid_minute: Some(source.valid_minute),
        }
    }
}

pub(crate) fn bind_leaf(
    host: &mut super::super::host::Repository,
    source: &super::super::super::SourceSelection,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    record: &neural_stream_memory_ir_query_core::query::Record,
    case_source: &super::super::cases::Source,
) -> Result<neural_stream_memory_ir_core::summary_zoom::RawLeaf, &'static str> {
    let observed = admitted_source(host, source, plan, record)?;
    if observed.bytes.is_empty()
        || FrozenBinding::persisted(&observed, record)
            != FrozenBinding::cohort(plan, record, case_source)
    {
        return Err("source bytes/chronology differ from frozen cohort");
    }
    frozen_leaf(&observed, record, case_source.valid_minute)
}

fn admitted_source<'a>(
    host: &'a mut super::super::host::Repository,
    source: &super::super::super::SourceSelection,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> Result<super::super::super::SourceObservation<'a>, &'static str> {
    if !super::super::super::admission::source::check(host, &source.request, record)
        .map_err(|_| "synthetic source admission unavailable")?
    {
        return Err("synthetic source admission unavailable");
    }
    super::super::super::SourcePort::read_source(host, plan, record, 4_194_304)
        .map_err(|_| "persisted source read unavailable")
}

fn frozen_leaf(
    observed: &super::super::super::SourceObservation<'_>,
    record: &neural_stream_memory_ir_query_core::query::Record,
    chronology: i64,
) -> Result<neural_stream_memory_ir_core::summary_zoom::RawLeaf, &'static str> {
    let end_bytes = u64::try_from(observed.bytes.len()).map_err(|_| "source byte length")?;
    Ok(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::super::super::leaf_identity(
            record.content_identity,
            super::super::super::ByteRange {
                start_bytes: 0,
                end_bytes,
            },
            observed.bytes,
        ),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes,
        chronology,
    })
}

pub(crate) fn source_page(
    host: &mut super::super::host::Repository,
    case: &super::super::cases::Case,
    config: &super::super::host::Config,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<
    (
        super::super::super::SourceSelection,
        neural_stream_memory_ir_query_core::query::Plan,
        neural_stream_memory_ir_query_core::query::Page,
    ),
    &'static str,
> {
    let source = super::super::query::selection(config, epoch, case.effective_minute, false)?;
    let (plan, page) = query_sources(host, &source)?;
    if (page.complete, page.truncated, page.records.len()) != (true, false, case.eligible_count()) {
        return Err("incomplete or withheld source page");
    }
    if page.exclusions.iter().any(|exclusion| {
        !matches!(
            exclusion.reason,
            neural_stream_memory_ir_query_core::query::ExclusionReason::Family
                | neural_stream_memory_ir_query_core::query::ExclusionReason::Time,
        )
    }) {
        return Err("incomplete or withheld source page");
    }
    Ok((source, plan, page))
}

fn query_sources(
    host: &mut super::super::host::Repository,
    source: &super::super::super::SourceSelection,
) -> Result<
    (
        neural_stream_memory_ir_query_core::query::Plan,
        neural_stream_memory_ir_query_core::query::Page,
    ),
    &'static str,
> {
    let plan =
        neural_stream_memory_ir_query_core::query::plan(source.request.clone(), source.policy)
            .map_err(|_| "source query plan unavailable")?;
    let page = crate::query::flow::execute_plan(host, &plan, crate::query::Source::Authoritative)
        .map_err(|_| "authoritative source query unavailable")?
        .page;
    Ok((plan, page))
}

pub(crate) struct CandidateInput<'a> {
    pub config: &'a super::super::host::Config,
    pub case: &'a super::super::cases::Case,
    pub source: &'a super::super::super::SourceSelection,
    pub plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub eligible: &'a [&'a super::super::cases::Source],
    pub span: NodeSpan,
    pub draft: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

pub(crate) fn candidate(
    host: &mut super::super::host::Repository,
    input: CandidateInput<'_>,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        Vec<String>,
    ),
    &'static str,
> {
    let segment = input
        .eligible
        .get(input.span.first..=input.span.last)
        .ok_or("invalid adjacent raw interval")?;
    let records = interval_records(segment, input.page)?;
    let (leaves, artifacts) = collect_lineage(host, &input, segment, records)?;
    let candidate = super::metadata::assemble_candidate(&input, leaves)?;
    neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate)
        .map_err(|_| "invalid candidate raw lineage")?;
    Ok((candidate, artifacts))
}

fn interval_records<'a>(
    segment: &[&super::super::cases::Source],
    page: &'a neural_stream_memory_ir_query_core::query::Page,
) -> Result<Vec<&'a neural_stream_memory_ir_query_core::query::Record>, &'static str> {
    let mut records = Vec::with_capacity(segment.len());
    for record in &page.records {
        if segment
            .iter()
            .any(|item| item.id == record.artifact_id.as_str())
        {
            records.push(record);
        }
    }
    if records.len() != segment.len() || records.is_empty() {
        return Err("original source interval incomplete");
    }
    Ok(records)
}

fn collect_lineage(
    host: &mut super::super::host::Repository,
    input: &CandidateInput<'_>,
    segment: &[&super::super::cases::Source],
    records: Vec<&neural_stream_memory_ir_query_core::query::Record>,
) -> Result<
    (
        Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
        Vec<String>,
    ),
    &'static str,
> {
    let mut leaves = Vec::with_capacity(records.len());
    let mut artifacts = Vec::with_capacity(records.len());
    for record in records {
        let source_input = segment
            .iter()
            .find(|item| item.id == record.artifact_id.as_str())
            .ok_or("source ID missing from fixed interval")?;
        leaves.push(bind_leaf(
            host,
            input.source,
            input.plan,
            record,
            source_input,
        )?);
        artifacts.push(record.artifact_id.as_str().to_owned());
    }
    Ok((leaves, artifacts))
}
