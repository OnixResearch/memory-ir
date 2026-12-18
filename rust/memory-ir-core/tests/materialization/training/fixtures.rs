pub type TestResult<T = ()> = Result<T, String>;
pub type Draft = neural_stream_memory_ir_core::materialization::training::Draft;
pub type Request = neural_stream_memory_ir_core::materialization::training::Request;
pub type Limits = neural_stream_memory_ir_core::materialization::training::Limits;
pub type Policy = neural_stream_memory_ir_core::materialization::training::Policy;
pub type Facts = neural_stream_memory_ir_core::materialization::training::Readiness;

pub const fn id(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

pub const fn limits() -> Limits {
    Limits {
        steps: 8,
        wall_ms: 1000,
        memory_bytes: 4096,
        dataset_bytes: 1024,
        tensor_bytes: 128,
        log_bytes: 512,
    }
}

pub fn policy(draft: &Draft) -> Policy {
    Policy {
        identity: draft.inputs.policy,
        limits: limits(),
    }
}

pub fn draft() -> TestResult<Draft> {
    let manifest = crate::fixtures::manifest()?;
    let old = manifest.bindings();
    assert!(!old.sources.is_empty());
    assert!(old.tensor.bytes > 0);
    let neural_stream_memory_ir_core::materialization::Derivation::Trained(recipe) = old.derivation
    else {
        return Err("the manifest fixture must be trained".into());
    };
    Ok(Draft {
        request: id(30),
        inputs: neural_stream_memory_ir_core::materialization::training::Inputs {
            base_model: old.base_model,
            evidence_set: old.evidence_set,
            sources: old.sources.clone(),
            recipe,
            compiler: old.compiler,
            policy: old.policy,
            task_scope: old.task_scope,
            repository_epoch: id(19),
            evaluation_plan: id(31),
            fallback: old.fallback,
            coordinator: Some(
                neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                    action_protocol: id(18),
                    repository_epoch: id(19),
                },
            ),
        },
        build: neural_stream_memory_ir_core::materialization::training::BuildBinding {
            derivation: id(32),
            input_closure: id(33),
            platform: id(34),
            toolchains: id(35),
            sandbox: id(36),
            environment: id(37),
            store: id(38),
            realizer: id(39),
            outputs: id(40),
            network_allowed: false,
        },
        output: neural_stream_memory_ir_core::materialization::training::OutputContract {
            tensor_format: old.tensor.format,
            transcript_schema: id(41),
        },
        services: neural_stream_memory_ir_core::materialization::training::Services {
            trainer: id(42),
            materializer: id(43),
            authority_scope: id(44),
        },
        limits: limits(),
    })
}

pub fn admit(draft: Draft) -> TestResult<Request> {
    let policy = policy(&draft);
    neural_stream_memory_ir_core::materialization::training::admit(draft, policy)
        .map_err(|error| format!("{error:?}"))
}

pub fn facts(
    request: &Request,
    binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Facts {
    let services = request.bindings().services;
    Facts {
        request_binding: binding,
        inputs_current: true,
        trainer: Some(services.trainer),
        materializer: Some(services.materializer),
        authority_scope: services.authority_scope,
        authority_decision: id(45),
        allowed: true,
        observed_at: 100,
        current_time: 100,
        valid_until: 101,
    }
}

pub fn change_build(
    draft: &mut Draft,
    index: u8,
    value: neural_stream_memory_ir_contracts_core::ContentIdentity,
) {
    let index = usize::from(index);
    let fields = [
        &mut draft.build.derivation,
        &mut draft.build.input_closure,
        &mut draft.build.platform,
        &mut draft.build.toolchains,
        &mut draft.build.sandbox,
        &mut draft.build.environment,
        &mut draft.build.store,
        &mut draft.build.realizer,
        &mut draft.build.outputs,
    ];
    assert_eq!(fields.len(), 9);
    assert!(index < fields.len());
    *fields[index] = value;
}

pub fn change_limit(limits: &mut Limits, index: u8, value: u64) {
    let index = usize::from(index);
    let fields = [
        &mut limits.steps,
        &mut limits.wall_ms,
        &mut limits.memory_bytes,
        &mut limits.dataset_bytes,
        &mut limits.tensor_bytes,
        &mut limits.log_bytes,
    ];
    assert_eq!(fields.len(), 6);
    assert!(index < fields.len());
    *fields[index] = value;
}
