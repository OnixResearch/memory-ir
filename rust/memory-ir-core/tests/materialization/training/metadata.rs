pub fn change(
    draft: &mut super::training_fixtures::Draft,
    index: u8,
    value: neural_stream_memory_ir_contracts_core::ContentIdentity,
) {
    match index {
        0 => {
            draft.inputs.base_model =
                neural_stream_memory_ir_core::patch::ModelIdentity::from_content(value)
        }
        1 => {
            draft.inputs.evidence_set =
                neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(value)
        }
        2 => {
            draft.inputs.compiler =
                neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(value)
        }
        _ => change_fields(draft, usize::from(index.saturating_sub(3)), value),
    }
}

const fn change_fields(
    draft: &mut super::training_fixtures::Draft,
    index: usize,
    value: neural_stream_memory_ir_contracts_core::ContentIdentity,
) {
    let input = &mut draft.inputs;
    let fields = [
        &mut draft.request,
        &mut input.recipe.semantic_inputs,
        &mut input.recipe.code,
        &mut input.recipe.optimizer,
        &mut input.recipe.seed_policy,
        &mut input.policy,
        &mut input.task_scope,
        &mut input.repository_epoch,
        &mut input.evaluation_plan,
        &mut input.fallback.identity,
        &mut input.fallback.disable_verification,
        &mut draft.output.tensor_format,
        &mut draft.output.transcript_schema,
        &mut draft.services.trainer,
        &mut draft.services.materializer,
        &mut draft.services.authority_scope,
    ];
    assert!(fields.len() == 16);
    assert!(index < fields.len());
    *fields[index] = value;
}
