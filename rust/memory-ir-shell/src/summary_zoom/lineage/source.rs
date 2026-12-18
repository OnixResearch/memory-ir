//! Validate exact source bytes against authorized immutable query records.

use super::model::SourcePort;

mod edges;

const FULL_SOURCE_BYTES: usize = 4_194_304;
const _: () =
    assert!(neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES == 4_194_304);

/// Canonical committed manifest and ordered authoritative original source
/// records. Neither an adapter's claimed completeness nor summary text
/// supplies these restricted graph edges.
pub struct ManifestInput<'a> {
    /// Exact immutable canonical candidate manifest bytes.
    pub manifest: &'a [u8],
    /// Content identity of those exact manifest bytes.
    pub manifest_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Canonical candidate payload content identity.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Candidate artifact owning these source edges.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Epoch of the authoritative ordered original source records.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Complete authoritative original source roster, each artifact once; a
    /// bound candidate may cover an exact subset identified by its immutable
    /// query-order IDs.
    pub records: &'a [neural_stream_memory_ir_query_core::query::Record],
}

/// Generated direct dependencies and their exact ordered child witness.
pub type GeneratedEdges = (
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    neural_stream_memory_ir_core::summary_zoom::invalidation::Witness,
);

/// Raw source edges and optional direct generated-child dependencies.
pub type ManifestEdges = (
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    Option<GeneratedEdges>,
);

fn is_complete_bound_page(page: &neural_stream_memory_ir_query_core::query::Page) -> bool {
    page.complete
        && !page.truncated
        && !page.exclusions.iter().any(|exclusion| {
            !matches!(
                exclusion.reason,
                neural_stream_memory_ir_query_core::query::ExclusionReason::Family
                    | neural_stream_memory_ir_query_core::query::ExclusionReason::Time
            )
        })
}

/// Select immutable bound source identities from the ORIGINAL complete query
/// result. Never construct another Page or reinterpret its restricted cursor.
pub(crate) fn select_bound_records(
    page: &neural_stream_memory_ir_query_core::query::Page,
    artifacts: &[String],
) -> Result<Vec<neural_stream_memory_ir_query_core::query::Record>, super::model::Error> {
    if !is_complete_bound_page(page) || artifacts.is_empty() || artifacts.len() > 64 {
        return Err(super::model::Error::Unavailable);
    }
    debug_assert!(page.complete);
    debug_assert!(!page.truncated);
    let mut selected = Vec::with_capacity(artifacts.len());
    for record in &page.records {
        if artifacts
            .iter()
            .any(|artifact| artifact == record.artifact_id.as_str())
        {
            selected.push(record.clone());
        }
    }
    if selected.len() != artifacts.len()
        || selected
            .iter()
            .zip(artifacts)
            .any(|(record, id)| record.artifact_id.as_str() != id)
    {
        return Err(super::model::Error::Binding);
    }
    Ok(selected)
}

/// Derive only source edges proven by the canonical manifest and original page.
pub fn edges_from_manifest(
    input: ManifestInput<'_>,
) -> Result<
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    super::model::Error,
> {
    all_edges_from_manifest(input).map(|(raw, _)| raw)
}

/// Distinct raw-provenance edges and actual generated-child dependencies.
pub fn all_edges_from_manifest(
    input: ManifestInput<'_>,
) -> Result<ManifestEdges, super::model::Error> {
    edges::derive(input)
}

pub(super) fn verify_sources<Host: SourcePort>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    page: &neural_stream_memory_ir_query_core::query::Page,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), super::model::Error> {
    read_selected_sources(host, plan, page, candidate, &[]).map(|_| ())
}

/// Verify every original source once; retain only requested page spans.
pub(super) fn read_selected_sources<Host: SourcePort>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    page: &neural_stream_memory_ir_query_core::query::Page,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    selected: &[u16],
) -> Result<Vec<Vec<u8>>, super::model::Error> {
    if candidate.leaves.len() != page.records.len() || !page.complete || page.truncated {
        return Err(super::model::Error::Binding);
    }
    read_selected_records(host, plan, &page.records, candidate, selected)
}

fn read_selected_records<Host: SourcePort>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    selected: &[u16],
) -> Result<Vec<Vec<u8>>, super::model::Error> {
    if candidate.leaves.len() != records.len() {
        return Err(super::model::Error::Binding);
    }
    debug_assert_eq!(candidate.leaves.len(), records.len());
    let mut spans = Vec::with_capacity(selected.len());
    for (index, (leaf, record)) in candidate.leaves.iter().zip(records).enumerate() {
        if leaf.source != record.content_identity || record.valid_time.from != Some(leaf.chronology)
        {
            return Err(super::model::Error::Content);
        }
        let source = host.read_source(plan, record, FULL_SOURCE_BYTES as u32)?;
        if source.bytes.len() > FULL_SOURCE_BYTES {
            return Err(super::model::Error::Content);
        }
        debug_assert!(source.bytes.len() <= FULL_SOURCE_BYTES);
        let span = usize::try_from(leaf.start_bytes)
            .ok()
            .zip(usize::try_from(leaf.end_bytes).ok())
            .and_then(|(start, end)| source.bytes.get(start..end));
        if source.epoch != plan.epoch || source.content_identity != record.content_identity {
            return Err(super::model::Error::Content);
        }
        let span = span.ok_or(super::model::Error::Content)?;
        if super::codec::digest(source.bytes) != leaf.source
            || super::codec::leaf_identity(
                leaf.source,
                super::codec::ByteRange {
                    start_bytes: leaf.start_bytes,
                    end_bytes: leaf.end_bytes,
                },
                span,
            ) != leaf.child
        {
            return Err(super::model::Error::Content);
        }
        if selected.get(spans.len()).copied() == u16::try_from(index).ok() {
            spans.push(span.to_vec());
        }
    }
    Ok(spans)
}

pub(crate) fn read_children_records<Host: SourcePort>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<Vec<Vec<u8>>, super::model::Error> {
    if records.len() != candidate.leaves.len() {
        return Err(super::model::Error::Binding);
    }
    let mut children = Vec::with_capacity(candidate.leaves.len());
    for (leaf, record) in candidate.leaves.iter().zip(records) {
        if leaf.source != record.content_identity || record.valid_time.from != Some(leaf.chronology)
        {
            return Err(super::model::Error::Content);
        }
        let observed = host.read_source(plan, record, FULL_SOURCE_BYTES as u32)?;
        if observed.epoch != plan.epoch || observed.content_identity != leaf.source {
            return Err(super::model::Error::Content);
        }
        if observed.bytes.len() > FULL_SOURCE_BYTES
            || super::codec::digest(observed.bytes) != leaf.source
        {
            return Err(super::model::Error::Content);
        }
        let start = usize::try_from(leaf.start_bytes).map_err(|_| super::model::Error::Content)?;
        let end = usize::try_from(leaf.end_bytes).map_err(|_| super::model::Error::Content)?;
        let bytes = observed
            .bytes
            .get(start..end)
            .ok_or(super::model::Error::Content)?;
        if super::codec::leaf_identity(
            leaf.source,
            super::codec::ByteRange {
                start_bytes: leaf.start_bytes,
                end_bytes: leaf.end_bytes,
            },
            bytes,
        ) != leaf.child
        {
            return Err(super::model::Error::Content);
        }
        children.push(bytes.to_vec());
    }
    debug_assert_eq!(children.len(), candidate.leaves.len());
    debug_assert_eq!(children.len(), records.len());
    Ok(children)
}

pub(super) struct SpanSources<'a> {
    pub(super) plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub(super) records: &'a [neural_stream_memory_ir_query_core::query::Record],
    pub(super) candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub(super) selected: &'a [u16],
    /// Spans a parent already read and verified for exactly these leaves.
    pub(super) verified: Option<&'a [Vec<u8>]>,
}

pub(super) fn inspect_spans<Host>(
    host: &mut Host,
    context: super::super::generation::BoundContext<'_>,
    sources: SpanSources<'_>,
) -> Result<Vec<Vec<u8>>, super::model::Error>
where
    Host: SourcePort
        + super::model::ContentPort
        + super::super::admission::AdmissionPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if let Some(generation) = &sources.candidate.generation {
        read_generated_spans(host, context, &sources, generation)
    } else {
        read_selected_records(
            host,
            sources.plan,
            sources.records,
            sources.candidate,
            sources.selected,
        )
    }
}

fn read_generated_spans<Host>(
    host: &mut Host,
    context: super::super::generation::BoundContext<'_>,
    sources: &SpanSources<'_>,
    generation: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
) -> Result<Vec<Vec<u8>>, super::model::Error>
where
    Host: SourcePort
        + super::model::ContentPort
        + super::super::admission::AdmissionPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if let Some(spans) = sources.verified {
        verify_generated(host, context, sources, generation, spans)?;
        return Ok(selected_spans(spans, sources.selected)
            .into_iter()
            .cloned()
            .collect());
    }
    let children = read_children_records(host, sources.plan, sources.records, sources.candidate)?;
    verify_generated(host, context, sources, generation, &children)?;
    Ok(selected_spans(children, sources.selected))
}

fn verify_generated<Host>(
    host: &mut Host,
    context: super::super::generation::BoundContext<'_>,
    sources: &SpanSources<'_>,
    generation: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
    children: &[Vec<u8>],
) -> Result<(), super::model::Error>
where
    Host: SourcePort
        + super::model::ContentPort
        + super::super::admission::AdmissionPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if generation.input_children.is_empty() {
        super::super::generation::verify_rendered(generation, children)
    } else {
        super::super::generation::verify_bound_rendered(
            host,
            context,
            sources.candidate,
            generation,
            super::super::generation::BoundSourceSpans {
                records: sources.records,
                spans: children,
            },
        )
    }
}

fn selected_spans<Span>(children: impl IntoIterator<Item = Span>, selected: &[u16]) -> Vec<Span> {
    let mut remaining = selected.iter().copied().peekable();
    children
        .into_iter()
        .enumerate()
        .filter_map(|(index, bytes)| {
            remaining
                .next_if_eq(&u16::try_from(index).ok()?)
                .map(|_| bytes)
        })
        .collect()
}

#[cfg(test)]
#[path = "source/tests.rs"]
mod tests;
