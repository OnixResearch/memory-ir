pub use super::fixtures::{PortFailure, TestResult, id, manifest};
pub use neural_stream_memory_ir_core::materialization::routing::{Permit, Reason, Scope, Target};
pub use neural_stream_memory_ir_shell::materialization::routing::{
    Facts, Failure, Observation, execute,
};

pub struct Host {
    pub facts: Facts,
    pub context_calls: u64,
    pub attempts: Vec<Permit>,
    pub effects: u64,
    pub context_failure: Option<PortFailure>,
    pub effect_failure: Option<PortFailure>,
    pub corrupt: bool,
}

pub fn host(manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest) -> Host {
    let bindings = manifest.bindings();
    let scope = Scope {
        request: id(30),
        manifest: bindings.identity,
        task: bindings.task_scope,
        input: id(31),
        cohort: id(32),
        budget: id(33),
        tensor_limit_bytes: 256,
        snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
            epoch: id(34),
            identity: id(35),
            policy: bindings.policy,
        },
    };
    let current = context(manifest);
    let facts = Facts {
        request: neural_stream_memory_ir_core::materialization::routing::Request {
            scope,
            current,
            reevaluation: None,
            exact_memory_override: false,
        },
        evidence: neural_stream_memory_ir_core::materialization::routing::Evidence {
            scope,
            status: neural_stream_memory_ir_core::materialization::AdapterStatus::Promoted,
            promotion: id(36),
            verification: bindings.verification_report,
            verified: true,
            tensor: bindings.tensor,
            fenced: false,
            disable_verified: true,
        },
        authority: neural_stream_memory_ir_core::materialization::routing::Authority {
            scope,
            decision: id(37),
            adapter_allowed: true,
            fallback: Some(bindings.fallback),
            observed_at: 10,
            current_time: 11,
            valid_until: 20,
        },
        fallback: neural_stream_memory_ir_core::materialization::routing::Fallback {
            scope,
            binding: bindings.fallback,
            admitted: true,
        },
    };
    assert_eq!(
        facts.request.current.dependencies.len(),
        bindings.sources.len()
    );
    assert_eq!(facts.request.current.coordinator, None);
    Host {
        facts,
        context_calls: 0,
        attempts: Vec::new(),
        effects: 0,
        context_failure: None,
        effect_failure: None,
        corrupt: false,
    }
}

fn context(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
) -> neural_stream_memory_ir_core::materialization::RemediationContext {
    let bindings = manifest.bindings();
    let mut dependencies = Vec::with_capacity(bindings.sources.len());
    for source in &bindings.sources {
        dependencies.push(
            neural_stream_memory_ir_core::materialization::DependencyObservation {
                artifact: source.artifact.clone(),
                content: source.content,
                status: neural_stream_memory_ir_core::materialization::DependencyStatus::Admitted,
            },
        );
    }
    assert!(!bindings.sources.is_empty());
    assert_eq!(dependencies.len(), bindings.sources.len());
    neural_stream_memory_ir_core::materialization::RemediationContext {
        base_model: bindings.base_model,
        evidence_set: bindings.evidence_set,
        compiler: bindings.compiler,
        policy: bindings.policy,
        coordinator: bindings.coordinator,
        dependencies,
    }
}

impl neural_stream_memory_ir_shell::materialization::routing::ContextPort for Host {
    fn current_context(&mut self, scope: Scope) -> Result<Facts, PortFailure> {
        self.context_calls += 1;
        self.context_failure.map_or(Ok(()), Err)?;
        assert_eq!(scope.manifest, self.facts.request.scope.manifest);
        Ok(self.facts.clone())
    }
}

impl neural_stream_memory_ir_shell::materialization::routing::InferencePort for Host {
    fn infer(&mut self, permit: Permit) -> Result<Observation, PortFailure> {
        self.attempts.push(permit);
        self.effect_failure.map_or(Ok(()), Err)?;
        self.effects += 1;
        Ok(Observation {
            permit,
            receipt: if self.corrupt { id(0) } else { id(38) },
            candidate: id(39),
            admitted_at: 11,
        })
    }
}
