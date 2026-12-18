#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename = "parametric-training-request")]
pub(super) struct Envelope {
    version: u32,
    identities: Vec<(String, String)>,
    sources: Vec<(String, String, String)>,
    coordinator: Option<(String, String)>,
    fallback_kind: String,
    network_allowed: bool,
    limits: [u64; 6],
}

pub(super) fn from_request(
    request: &neural_stream_memory_ir_core::materialization::training::Request,
) -> Envelope {
    let draft = request.bindings();
    let inputs = &draft.inputs;
    let limits = draft.limits;
    debug_assert!(!inputs.sources.is_empty());
    debug_assert!(!draft.build.network_allowed);
    Envelope {
        version: 2,
        identities: identities(draft),
        sources: inputs
            .sources
            .iter()
            .map(|source| {
                (
                    source.artifact.as_str().to_string(),
                    hex(source.content),
                    role(source.role).to_string(),
                )
            })
            .collect(),
        coordinator: inputs
            .coordinator
            .map(|value| (hex(value.action_protocol), hex(value.repository_epoch))),
        fallback_kind: match inputs.fallback.kind {
            neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory => {
                "explicit-memory"
            }
            neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase => {
                "immutable-base"
            }
        }
        .to_string(),
        network_allowed: draft.build.network_allowed,
        limits: [
            limits.steps,
            limits.wall_ms,
            limits.memory_bytes,
            limits.dataset_bytes,
            limits.tensor_bytes,
            limits.log_bytes,
        ],
    }
}

fn identities(
    draft: &neural_stream_memory_ir_core::materialization::training::Draft,
) -> Vec<(String, String)> {
    let input = &draft.inputs;
    let build = draft.build;
    let fields = [
        ("request", draft.request),
        ("base_model", input.base_model.content_identity()),
        ("evidence_set", input.evidence_set.content_identity()),
        ("semantic_inputs", input.recipe.semantic_inputs),
        ("training_code", input.recipe.code),
        ("optimizer", input.recipe.optimizer),
        ("seed_policy", input.recipe.seed_policy),
        ("compiler", input.compiler.content_identity()),
        ("policy", input.policy),
        ("task_scope", input.task_scope),
        ("repository_epoch", input.repository_epoch),
        ("evaluation_plan", input.evaluation_plan),
        ("fallback", input.fallback.identity),
        ("disable_verification", input.fallback.disable_verification),
        ("derivation", build.derivation),
        ("input_closure", build.input_closure),
        ("platform", build.platform),
        ("toolchains", build.toolchains),
        ("sandbox", build.sandbox),
        ("environment", build.environment),
        ("store", build.store),
        ("realizer", build.realizer),
        ("outputs", build.outputs),
        ("tensor_format", draft.output.tensor_format),
        ("transcript_schema", draft.output.transcript_schema),
        ("trainer", draft.services.trainer),
        ("materializer", draft.services.materializer),
        ("authority_scope", draft.services.authority_scope),
    ];
    debug_assert_eq!(fields.len(), 28);
    debug_assert!(
        fields
            .iter()
            .all(|(_, identity)| identity.digest_bytes() != [0; 32])
    );
    let mut encoded = Vec::with_capacity(fields.len());
    for (role, identity) in fields {
        encoded.push((role.to_string(), hex(identity)));
    }
    encoded
}

/// Stable label of one source role. A role change changes the binding, so
/// readiness, permits and products of one role never transfer to the other.
const fn role(value: neural_stream_memory_ir_core::materialization::SourceRole) -> &'static str {
    match value {
        neural_stream_memory_ir_core::materialization::SourceRole::Internalized => "internalized",
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference => {
            "read-at-inference"
        }
    }
}

fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
