//! Canonical generation bindings embedded in the authorized lineage manifest.

mod child;

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename = "SummaryGenerationRecordV1")]
pub(super) struct Wire {
    repository_parent: [u8; 32],
    input_manifest: [u8; 32],
    input_manifest_bytes: Vec<u8>,
    #[serde(default = "empty_children")]
    input_children: Vec<child::Wire>,
    #[serde(default = "empty_order")]
    raw_order: Vec<u16>,
    #[serde(default = "empty_artifacts")]
    raw_artifacts: Vec<String>,
    template_identity: [u8; 32],
    #[serde(default)]
    verbatim_children: bool,
    prefix: Vec<u8>,
    separator: Vec<u8>,
    suffix: Vec<u8>,
    input_identity: [u8; 32],
    rendered_input: Vec<u8>,
    model_revision: [u8; 32],
    max_output_tokens: u32,
    temperature_ppm: u32,
    top_p_ppm: u32,
    #[serde(default)]
    top_k: u32,
    seed: u64,
    output_identity: [u8; 32],
    output: Vec<u8>,
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryGenerationRecordV1")]
pub(super) struct Ref<'a> {
    repository_parent: [u8; 32],
    input_manifest: [u8; 32],
    input_manifest_bytes: &'a [u8],
    input_children: child::Seq<'a>,
    raw_order: &'a [u16],
    raw_artifacts: &'a [String],
    template_identity: [u8; 32],
    verbatim_children: bool,
    prefix: &'a [u8],
    separator: &'a [u8],
    suffix: &'a [u8],
    input_identity: [u8; 32],
    rendered_input: &'a [u8],
    model_revision: [u8; 32],
    max_output_tokens: u32,
    temperature_ppm: u32,
    top_p_ppm: u32,
    top_k: u32,
    seed: u64,
    output_identity: [u8; 32],
    output: &'a [u8],
}

fn is_false(value: &bool) -> bool {
    !value
}

fn empty_indices(value: &[u16]) -> bool {
    value.is_empty()
}

fn empty_strings(value: &[String]) -> bool {
    value.is_empty()
}

const fn empty_children() -> Vec<child::Wire> {
    Vec::new()
}

const fn empty_order() -> Vec<u16> {
    Vec::new()
}

const fn empty_artifacts() -> Vec<String> {
    Vec::new()
}

impl<'a> From<&'a neural_stream_memory_ir_core::summary_zoom::generation::Record> for Ref<'a> {
    fn from(value: &'a neural_stream_memory_ir_core::summary_zoom::generation::Record) -> Self {
        Self {
            repository_parent: value.repository_parent.content_identity().digest_bytes(),
            input_manifest: value.input_manifest.digest_bytes(),
            input_manifest_bytes: &value.input_manifest_bytes,
            input_children: child::Seq(&value.input_children),
            raw_order: &value.raw_order,
            raw_artifacts: &value.raw_artifacts,
            template_identity: value.template_identity.digest_bytes(),
            verbatim_children: matches!(
                value.template.framing,
                neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim
            ),
            prefix: &value.template.prefix,
            separator: &value.template.separator,
            suffix: &value.template.suffix,
            input_identity: value.input_identity.digest_bytes(),
            rendered_input: &value.rendered_input,
            model_revision: value.model_revision.digest_bytes(),
            max_output_tokens: value.decoding.max_output_tokens,
            temperature_ppm: value.decoding.temperature_ppm,
            top_p_ppm: value.decoding.top_p_ppm,
            top_k: value.decoding.top_k,
            seed: value.decoding.seed,
            output_identity: value.output_identity.digest_bytes(),
            output: &value.output,
        }
    }
}

impl TryFrom<Wire> for neural_stream_memory_ir_core::summary_zoom::generation::Record {
    type Error = super::super::model::Error;

    fn try_from(value: Wire) -> Result<Self, Self::Error> {
        Ok(Self {
            repository_parent:
                neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        value.repository_parent,
                    ),
                ),
            input_manifest: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                value.input_manifest,
            ),
            input_manifest_bytes: value.input_manifest_bytes,
            input_children: value
                .input_children
                .into_iter()
                .map(child::Wire::into_input)
                .collect::<Result<_, _>>()?,
            raw_order: value.raw_order,
            raw_artifacts: value.raw_artifacts,
            template_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                value.template_identity,
            ),
            template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
                framing: if value.verbatim_children {
                    neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim
                } else {
                    neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed
                },
                prefix: value.prefix,
                separator: value.separator,
                suffix: value.suffix,
            },
            input_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                value.input_identity,
            ),
            rendered_input: value.rendered_input,
            model_revision: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                value.model_revision,
            ),
            decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
                max_output_tokens: value.max_output_tokens,
                temperature_ppm: value.temperature_ppm,
                top_p_ppm: value.top_p_ppm,
                top_k: value.top_k,
                seed: value.seed,
            },
            output_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                value.output_identity,
            ),
            output: value.output,
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryGenerationInputV1")]
struct InputManifest<'a> {
    schema: &'static str,
    epoch: [u8; 32],
    children: super::IdentitySeq<'a>,
    leaves: super::LeafSeq<'a>,
    template_identity: [u8; 32],
    #[serde(skip_serializing_if = "child::is_empty")]
    input_children: child::Seq<'a>,
    #[serde(skip_serializing_if = "empty_indices")]
    raw_order: &'a [u16],
    #[serde(skip_serializing_if = "empty_strings")]
    raw_artifacts: &'a [String],
}

/// Canonical ordered child/span/epoch/template input identity, independent of output.
pub(crate) fn input_manifest(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    template_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    input_children: &[neural_stream_memory_ir_core::summary_zoom::generation::InputChild],
    raw_order: &[u16],
    raw_artifacts: &[String],
) -> Result<Vec<u8>, super::super::model::Error> {
    encode_input(InputManifest {
        schema: "neural-stream.summary-generation-input.v1",
        epoch: candidate.epoch.content_identity().digest_bytes(),
        children: super::IdentitySeq(&candidate.children),
        leaves: super::LeafSeq(&candidate.leaves),
        template_identity: template_identity.digest_bytes(),
        input_children: child::Seq(input_children),
        raw_order,
        raw_artifacts,
    })
}

fn encode_input(wire: InputManifest<'_>) -> Result<Vec<u8>, super::super::model::Error> {
    Ok(kamacite_core::encode_typed_preserves(
        &wire,
        kamacite_core::PreservesSchema {
            schema_version: "neural-stream.summary-generation-input.v1",
            root_label: "SummaryGenerationInputV1",
        },
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes)
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryGenerationTemplateV1")]
struct TemplateRef<'a> {
    #[serde(skip_serializing_if = "is_false")]
    verbatim_children: bool,
    prefix: &'a [u8],
    separator: &'a [u8],
    suffix: &'a [u8],
}

pub(crate) fn template_bytes(
    template: &neural_stream_memory_ir_core::summary_zoom::generation::Template,
) -> Result<Vec<u8>, super::super::model::Error> {
    Ok(kamacite_core::encode_typed_preserves(
        &TemplateRef {
            verbatim_children: matches!(
                template.framing,
                neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim
            ),
            prefix: &template.prefix,
            separator: &template.separator,
            suffix: &template.suffix,
        },
        kamacite_core::PreservesSchema {
            schema_version: "neural-stream.summary-generation-template.v1",
            root_label: "SummaryGenerationTemplateV1",
        },
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes)
}
