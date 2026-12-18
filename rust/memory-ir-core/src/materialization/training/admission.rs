/// Admit a bounded pre-training request without claiming an output or effect.
// r[impl parametric_memory.manifest]
// r[impl parametric_memory.boundary]
pub fn admit(
    mut draft: super::Draft,
    policy: super::Policy,
) -> Result<super::Request, super::Error> {
    if draft.inputs.policy != policy.identity {
        return Err(super::Error::PolicyMismatch);
    }
    validate_inputs(&draft.inputs)?;
    validate_build(&draft)?;
    super::super::admission::validate_sources(&draft.inputs.sources)?;
    validate_limits(draft.limits, policy.limits)?;
    if draft.build.network_allowed {
        return Err(super::Error::NetworkDenied);
    }
    draft
        .inputs
        .sources
        .sort_by(|left, right| left.artifact.cmp(&right.artifact));
    debug_assert!(!draft.inputs.sources.is_empty());
    debug_assert!(draft.inputs.sources.len() <= super::super::MAX_SOURCES);
    Ok(super::Request(draft))
}

fn validate_inputs(inputs: &super::Inputs) -> Result<(), super::Error> {
    let identities = [
        (inputs.base_model.content_identity(), "base_model"),
        (inputs.evidence_set.content_identity(), "evidence_set"),
        (inputs.recipe.semantic_inputs, "semantic_inputs"),
        (inputs.recipe.code, "training_code"),
        (inputs.recipe.optimizer, "optimizer"),
        (inputs.recipe.seed_policy, "seed_policy"),
        (inputs.compiler.content_identity(), "compiler"),
        (inputs.policy, "policy"),
        (inputs.task_scope, "task_scope"),
        (inputs.repository_epoch, "repository_epoch"),
        (inputs.evaluation_plan, "evaluation_plan"),
        (inputs.fallback.identity, "fallback"),
        (inputs.fallback.disable_verification, "disable_verification"),
    ];
    for (identity, field) in identities {
        super::super::admission::required(identity, field)?;
    }
    if let Some(coordinator) = inputs.coordinator {
        super::super::admission::required(coordinator.action_protocol, "action_protocol")?;
        super::super::admission::required(coordinator.repository_epoch, "coordinator_epoch")?;
        if coordinator.repository_epoch != inputs.repository_epoch {
            return Err(super::Error::CoordinatorEpoch);
        }
    }
    debug_assert_ne!(inputs.policy.digest_bytes(), [0; 32]);
    debug_assert_ne!(inputs.repository_epoch.digest_bytes(), [0; 32]);
    Ok(())
}

fn validate_build(draft: &super::Draft) -> Result<(), super::Error> {
    let build = draft.build;
    let identities = [
        (draft.request, "request"),
        (build.derivation, "derivation"),
        (build.input_closure, "input_closure"),
        (build.platform, "platform"),
        (build.toolchains, "toolchains"),
        (build.sandbox, "sandbox"),
        (build.environment, "environment"),
        (build.store, "store"),
        (build.realizer, "realizer"),
        (build.outputs, "outputs"),
        (draft.output.tensor_format, "tensor_format"),
        (draft.output.transcript_schema, "transcript_schema"),
        (draft.services.trainer, "trainer"),
        (draft.services.materializer, "materializer"),
        (draft.services.authority_scope, "authority_scope"),
    ];
    for (identity, field) in identities {
        super::super::admission::required(identity, field)?;
    }
    debug_assert_ne!(build.derivation.digest_bytes(), [0; 32]);
    debug_assert_ne!(build.input_closure.digest_bytes(), [0; 32]);
    Ok(())
}

fn validate_limits(request: super::Limits, policy: super::Limits) -> Result<(), super::Error> {
    let pairs = [
        (request.steps, policy.steps),
        (request.wall_ms, policy.wall_ms),
        (request.memory_bytes, policy.memory_bytes),
        (request.dataset_bytes, policy.dataset_bytes),
        (request.tensor_bytes, policy.tensor_bytes),
        (request.log_bytes, policy.log_bytes),
    ];
    for (requested, maximum) in pairs {
        if requested == 0 || maximum == 0 || requested > maximum {
            return Err(super::Error::ResourceLimit);
        }
    }
    Ok(())
}
