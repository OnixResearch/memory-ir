//! Bound generation: only authorized child bytes enter a tool-free model port.

mod admission;
mod bound;
mod flow;
mod input;
pub use admission::{AdmissionIntent, RepositoryIntent};
pub use flow::{generate, generate_bound};

/// One exact preregistered source-bound summary template.
pub(crate) fn synthetic_template()
-> neural_stream_memory_ir_core::summary_zoom::generation::Template {
    neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
        prefix: bound::PREFIX.to_vec(),
        separator: Vec::new(),
        suffix: bound::SUFFIX.to_vec(),
    }
}

pub(crate) const fn synthetic_frame() -> (&'static [u8], &'static [u8]) {
    (bound::PREFIX, bound::SUFFIX)
}

/// Fixed source, readback, model and admission inputs for one generation.
pub struct Request {
    /// Authoritative original-source query, before inference and on readback.
    pub source: super::lineage::SourceSelection,
    /// Separately authorized candidate query at the planned publication epoch.
    pub node: super::lineage::SourceSelection,
    /// Candidate with exact ordered sources, before generation output is added.
    pub candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    /// Template and bounded tool-free model settings.
    pub invocation: Invocation,
    /// Admission authority and planned atomic repository transition.
    pub intent: AdmissionIntent,
}

/// Explicit two-child input manifest for a candidate with complete raw
/// provenance; summary descriptors alone are never admission or read authority.
pub struct BoundRequest {
    /// Normal generation inputs and atomic repository authority.
    pub request: Request,
    /// Exactly two actual adjacent raw or admitted summary inputs.
    pub inputs: Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
    /// Query-order source IDs selected from the unchanged authoritative page.
    pub source_artifacts: Vec<String>,
}

/// Model settings fixed before any source is read or inference begins.
pub struct Invocation {
    /// Exact byte-rendering template.
    pub template: neural_stream_memory_ir_core::summary_zoom::generation::Template,
    /// Exact model revision identity.
    pub model_revision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit decoding settings and seed.
    pub decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding,
}

/// Only a published, observed admission yields a recorded candidate.
pub enum Outcome {
    /// The original canonical byte batch and repository pointer were observed published.
    Published {
        /// Readback-eligible untrusted candidate; still not a verified claim.
        candidate: Box<neural_stream_memory_ir_core::summary_zoom::Candidate>,
        /// Observed admission receipt, not a planned effect.
        receipt: Box<crate::ingestion::AdmissionReceipt>,
    },
    /// No readable candidate, whether absent, hidden, or unavailable after
    /// publication. Any observed write receipt remains in the restricted
    /// admission-receipt port; this carries no identities or counts.
    Unavailable,
    /// Admission was rejected, quarantined, replayed, or failed to persist.
    NotPublished(crate::ingestion::AdmissionOutcome),
}

/// Tool-free model invocation. No retrieval, callback, or tool-call interface exists.
pub trait ModelPort {
    /// Produce raw candidate text from exactly these bytes and declared model settings.
    fn infer(
        &mut self,
        input: &[u8],
        revision: neural_stream_memory_ir_contracts_core::ContentIdentity,
        decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding,
        max_bytes: u32,
    ) -> Result<Vec<u8>, super::lineage::Error>;
}

/// Rehash canonical generation fields and independently bound ordered input manifest.
pub(crate) fn verify_record(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    record: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
) -> Result<(), super::lineage::Error> {
    neural_stream_memory_ir_core::summary_zoom::generation::validate(candidate, record)
        .map_err(|_| super::lineage::Error::Binding)?;
    if super::lineage::codec::digest(&super::lineage::codec::generation::template_bytes(
        &record.template,
    )?) != record.template_identity
        || super::lineage::codec::digest(&record.input_manifest_bytes) != record.input_manifest
        || super::lineage::codec::generation::input_manifest(
            candidate,
            record.template_identity,
            &record.input_children,
            &record.raw_order,
            &record.raw_artifacts,
        )? != record.input_manifest_bytes
    {
        return Err(super::lineage::Error::Binding);
    }
    if super::lineage::codec::digest(&record.rendered_input) != record.input_identity
        || super::lineage::codec::digest(&record.output) != record.output_identity
    {
        return Err(super::lineage::Error::Binding);
    }
    debug_assert!(!record.input_manifest_bytes.is_empty());
    debug_assert!(!record.output.is_empty());
    Ok(())
}

/// Check exact rendered bytes against freshly authorized immutable source spans.
pub(crate) fn verify_rendered(
    record: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
    children: &[Vec<u8>],
) -> Result<(), super::lineage::Error> {
    let slices: Vec<_> = children.iter().map(Vec::as_slice).collect();
    let rendered =
        neural_stream_memory_ir_core::summary_zoom::generation::render(&record.template, &slices)
            .map_err(|_| super::lineage::Error::Binding)?;
    if rendered != record.rendered_input {
        return Err(super::lineage::Error::Binding);
    }
    Ok(())
}

/// Borrowed node and original-source authority for a bound child replay.
pub(crate) struct BoundContext<'a> {
    /// Authorized candidate-node query.
    pub(crate) node: &'a super::lineage::SourceSelection,
    /// Authorized original-source query.
    pub(crate) source: &'a super::lineage::SourceSelection,
    /// Candidate artifact whose direct children are being replayed.
    pub(crate) parent_artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
}

/// Authoritatively selected records paired with their freshly read child spans.
pub(crate) struct BoundSourceSpans<'a> {
    pub(crate) records: &'a [neural_stream_memory_ir_query_core::query::Record],
    pub(crate) spans: &'a [Vec<u8>],
}

/// Verify the rendered prompt of a committed source-bound generation.
pub(crate) fn verify_bound_rendered<Host>(
    host: &mut Host,
    context: BoundContext<'_>,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    record: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
    observed: BoundSourceSpans<'_>,
) -> Result<(), super::lineage::Error>
where
    Host: super::admission::AdmissionPort
        + super::lineage::ContentPort
        + super::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let rendered = bound::render(
        host,
        context,
        candidate,
        bound::RenderInputs {
            template: &record.template,
            inputs: &record.input_children,
            raw_order: &record.raw_order,
            raw_artifacts: &record.raw_artifacts,
        },
        observed,
    )?;
    if rendered != record.rendered_input {
        return Err(super::lineage::Error::Binding);
    }
    debug_assert_eq!(record.input_children.len(), 2);
    debug_assert_eq!(rendered.len(), record.rendered_input.len());
    Ok(())
}

const fn zero_digest(bytes: [u8; 32]) -> bool {
    let mut offset_bytes = 0;
    while offset_bytes < bytes.len() {
        if bytes[offset_bytes] != 0 {
            return false;
        }
        offset_bytes += 1;
    }
    true
}

pub(super) const fn validate_invocation(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    invocation: &Invocation,
    repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), super::lineage::Error> {
    if candidate.generation.is_some()
        || zero_digest(repository_parent.content_identity().digest_bytes())
        || zero_digest(invocation.model_revision.digest_bytes())
    {
        return Err(super::lineage::Error::Binding);
    }
    if invocation.decoding.max_output_tokens == 0 || invocation.decoding.temperature_ppm > 1_000_000
    {
        return Err(super::lineage::Error::Binding);
    }
    if invocation.decoding.top_p_ppm > 1_000_000 || invocation.decoding.top_k > 4096 {
        return Err(super::lineage::Error::Binding);
    }
    let literal_bytes = invocation
        .template
        .prefix
        .len()
        .saturating_add(invocation.template.separator.len())
        .saturating_add(invocation.template.suffix.len());
    if literal_bytes > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES {
        return Err(super::lineage::Error::Binding);
    }
    debug_assert!(candidate.generation.is_none());
    debug_assert!(
        literal_bytes <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    Ok(())
}

#[cfg(test)]
#[path = "generation/tests.rs"]
mod tests;
