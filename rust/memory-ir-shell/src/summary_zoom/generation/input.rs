//! Authoritative child admission, byte-size preflight, and exact input rendering.

mod page;

/// Bytes and identities prepared before invoking the tool-free model port.
pub(super) struct Prepared {
    pub(super) template_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) input_manifest_bytes: Vec<u8>,
    pub(super) input_children:
        Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
    pub(super) raw_order: Vec<u16>,
    pub(super) raw_artifacts: Vec<String>,
    pub(super) rendered_input: Vec<u8>,
}

pub(super) struct SourcePolicy<'a> {
    pub(super) template: &'a neural_stream_memory_ir_core::summary_zoom::generation::Template,
    pub(super) node_artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(super) repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub(super) is_declared_restricted: bool,
}

pub(super) fn prepare<Host>(
    host: &mut Host,
    source: &super::super::lineage::SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    policy: &SourcePolicy<'_>,
) -> Result<Prepared, super::super::lineage::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if !matches!(
        policy.template.framing,
        neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed
    ) {
        return Err(super::super::lineage::Error::Binding);
    }
    // The independently canonical template and ordered manifest are bounded
    // before model invocation; span lengths are checked before any content read.
    let template_bytes = super::super::lineage::codec::generation::template_bytes(policy.template)?;
    if template_bytes.len() > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES {
        return Err(super::super::lineage::Error::Binding);
    }
    let template_identity = super::super::lineage::codec::digest(&template_bytes);
    let input_manifest_bytes = super::super::lineage::codec::generation::input_manifest(
        candidate,
        template_identity,
        &[],
        &[],
        &[],
    )?;
    if input_manifest_bytes.len()
        > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    {
        return Err(super::super::lineage::Error::Binding);
    }
    let (_, children) = page::admitted_children(host, source, candidate, policy, None)?;
    let slices: Vec<_> = children.iter().map(Vec::as_slice).collect();
    let rendered_input =
        neural_stream_memory_ir_core::summary_zoom::generation::render(policy.template, &slices)
            .map_err(|_| super::super::lineage::Error::Binding)?;
    debug_assert!(!rendered_input.is_empty());
    debug_assert!(
        rendered_input.len() <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    Ok(Prepared {
        template_identity,
        input_manifest_bytes,
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        rendered_input,
    })
}

/// Source-bound exact ASCII input: re-authorize every raw descendant and
/// independently inspect each admitted summary child before the model call.
pub(super) struct BoundSelection<'a> {
    pub(super) node: &'a super::super::lineage::SourceSelection,
    pub(super) candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub(super) inputs: Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
    pub(super) source_artifacts: &'a [String],
}

struct TemplateBinding {
    bytes: Vec<u8>,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

fn bind_template(
    policy: &SourcePolicy<'_>,
) -> Result<TemplateBinding, super::super::lineage::Error> {
    let bytes = super::super::lineage::codec::generation::template_bytes(policy.template)?;
    let identity = super::super::lineage::codec::digest(&bytes);
    Ok(TemplateBinding { bytes, identity })
}

fn bound_manifest(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    inputs: &[neural_stream_memory_ir_core::summary_zoom::generation::InputChild],
    raw_order: &[u16],
    raw_artifacts: &[String],
    template: &TemplateBinding,
) -> Result<Vec<u8>, super::super::lineage::Error> {
    let input_manifest_bytes = super::super::lineage::codec::generation::input_manifest(
        candidate,
        template.identity,
        inputs,
        raw_order,
        raw_artifacts,
    )?;
    if template.bytes.len() > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
        || input_manifest_bytes.len()
            > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    {
        return Err(super::super::lineage::Error::Binding);
    }
    debug_assert!(
        template.bytes.len() <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    debug_assert!(
        input_manifest_bytes.len()
            <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    Ok(input_manifest_bytes)
}

pub(super) fn prepare_bound<Host>(
    host: &mut Host,
    source: &super::super::lineage::SourceSelection,
    policy: &SourcePolicy<'_>,
    bound: BoundSelection<'_>,
) -> Result<Prepared, super::super::lineage::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let BoundSelection {
        node,
        candidate,
        inputs,
        source_artifacts,
    } = bound;
    let template = bind_template(policy)?;
    let (records, spans) =
        page::admitted_children(host, source, candidate, policy, Some(source_artifacts))?;
    let (raw_order, raw_artifacts) = super::bound::chronology(host, source, candidate, &records)?;
    neural_stream_memory_ir_core::summary_zoom::generation::validate_inputs(
        candidate,
        policy.template,
        &raw_order,
        &raw_artifacts,
        &inputs,
    )
    .map_err(|_| super::super::lineage::Error::Binding)?;
    let input_manifest_bytes =
        bound_manifest(candidate, &inputs, &raw_order, &raw_artifacts, &template)?;
    let rendered_input = super::bound::render(
        host,
        super::BoundContext {
            node,
            source,
            parent_artifact: policy.node_artifact,
        },
        candidate,
        super::bound::RenderInputs {
            template: policy.template,
            inputs: &inputs,
            raw_order: &raw_order,
            raw_artifacts: &raw_artifacts,
        },
        super::BoundSourceSpans {
            records: &records,
            spans: &spans,
        },
    )?;
    debug_assert_eq!(records.len(), candidate.leaves.len());
    debug_assert_eq!(spans.len(), records.len());
    Ok(Prepared {
        template_identity: template.identity,
        input_manifest_bytes,
        input_children: inputs,
        raw_order,
        raw_artifacts,
        rendered_input,
    })
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
