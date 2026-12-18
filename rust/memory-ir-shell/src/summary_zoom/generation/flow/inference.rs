//! Bounded authorized input preparation and tool-free model invocation.

pub(super) struct ModelCall<'a> {
    pub(super) source: &'a super::super::super::lineage::SourceSelection,
    pub(super) node: &'a super::super::super::lineage::SourceSelection,
    pub(super) candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub(super) invocation: &'a super::super::Invocation,
    pub(super) policy: super::super::input::SourcePolicy<'a>,
    pub(super) inputs: Option<(
        Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
        Vec<String>,
    )>,
}

fn validate_shape(output: &[u8]) -> Result<(), super::super::super::lineage::Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ModelObject {
        facts: serde_json::Value,
        omitted: serde_json::Value,
        uncertainty: serde_json::Value,
    }
    let object: ModelObject =
        serde_json::from_slice(output).map_err(|_| super::super::super::lineage::Error::Binding)?;
    if !object.facts.is_array() || !object.omitted.is_array() || !object.uncertainty.is_string() {
        return Err(super::super::super::lineage::Error::Binding);
    }
    Ok(())
}

pub(super) fn infer_checked<Host>(
    host: &mut Host,
    input: ModelCall<'_>,
) -> Result<(super::super::input::Prepared, Vec<u8>), super::super::super::lineage::Error>
where
    Host: super::super::ModelPort
        + super::super::super::admission::AdmissionPort
        + super::super::super::lineage::SourcePort
        + super::super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let ModelCall {
        source,
        node,
        candidate,
        invocation,
        policy,
        inputs,
    } = input;
    let prepared = if let Some((inputs, source_artifacts)) = inputs {
        super::super::input::prepare_bound(
            host,
            source,
            &policy,
            super::super::input::BoundSelection {
                node,
                candidate,
                inputs,
                source_artifacts: &source_artifacts,
            },
        )?
    } else {
        super::super::input::prepare(host, source, candidate, &policy)?
    };
    // Model can neither fetch other sources nor call tools through this port.
    let output = host.infer(
        &prepared.rendered_input,
        invocation.model_revision,
        invocation.decoding,
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES as u32,
    )?;
    if output.is_empty()
        || output.len() > neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
        || core::str::from_utf8(&output).is_err()
    {
        return Err(super::super::super::lineage::Error::Binding);
    }
    if !prepared.input_children.is_empty() {
        validate_shape(&output)?;
    }
    debug_assert!(!output.is_empty());
    debug_assert!(
        output.len() <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    Ok((prepared, output))
}
