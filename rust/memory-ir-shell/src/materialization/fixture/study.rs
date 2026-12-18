//! Static fixture inputs: manifest, routing scope, and quiescence request.

/// Fixed parameter byte count of the frozen scalar tensor contract.
pub const TENSOR_BYTES: u64 = 102;

/// Build the single frozen candidate manifest for this pilot.
pub fn manifest()
-> Result<neural_stream_memory_ir_core::materialization::AdapterManifest, super::Failure> {
    let source = neural_stream_memory_ir_core::materialization::SourceDependency {
        artifact: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
            "retained-scalar-corpus",
        )
        .map_err(|_error| super::Failure::Binding)?,
        content: super::identity(3),
        role: neural_stream_memory_ir_core::materialization::SourceRole::Internalized,
    };
    let draft = neural_stream_memory_ir_core::materialization::ManifestDraft {
        identity: super::identity(1),
        base_model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
            super::identity(2),
        ),
        evidence_set: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(
            super::identity(3),
        ),
        sources: vec![source],
        derivation: neural_stream_memory_ir_core::materialization::Derivation::Trained(
            neural_stream_memory_ir_core::materialization::TrainingBinding {
                semantic_inputs: super::identity(5),
                code: super::identity(6),
                optimizer: super::identity(7),
                seed_policy: super::identity(8),
            },
        ),
        tensor: neural_stream_memory_ir_core::materialization::TensorBinding {
            delta: super::identity(9),
            format: super::identity(10),
            bytes: TENSOR_BYTES,
        },
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(
            super::identity(11),
        ),
        policy: super::identity(12),
        verification_report: super::identity(13),
        task_scope: super::identity(14),
        fallback: neural_stream_memory_ir_core::materialization::FallbackBinding {
            kind: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            identity: super::identity(15),
            disable_verification: super::identity(16),
        },
        coordinator: Some(
            neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                action_protocol: super::identity(17),
                repository_epoch: super::identity(19),
            },
        ),
    };
    let manifest = neural_stream_memory_ir_core::materialization::admit_manifest(draft)
        .map_err(|_error| super::Failure::Binding)?;
    assert_eq!(manifest.bindings().tensor.bytes, TENSOR_BYTES);
    debug_assert_eq!(manifest.bindings().task_scope, super::identity(14));
    Ok(manifest)
}

/// Observed lifecycle facts supplied to one routing decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lifecycle {
    /// Observed lifecycle state, authenticated outside the core.
    pub status: neural_stream_memory_ir_core::materialization::AdapterStatus,
    /// Whether the current route fence is observed.
    pub is_fenced: bool,
    /// Whether exact explicit memory must override parametric output.
    pub is_exact_memory: bool,
}

/// One complete routing case with a supplied lifecycle observation.
#[derive(Debug)]
pub struct RoutingCase {
    /// Structurally admitted candidate.
    pub manifest: neural_stream_memory_ir_core::materialization::AdapterManifest,
    /// Current request, repository facts, and override intent.
    pub request: neural_stream_memory_ir_core::materialization::routing::Request,
    /// Supplied lifecycle and tensor observation.
    pub evidence: neural_stream_memory_ir_core::materialization::routing::Evidence,
    /// Supplied external authority.
    pub authority: neural_stream_memory_ir_core::materialization::routing::Authority,
    /// Supplied admitted fallback.
    pub fallback: neural_stream_memory_ir_core::materialization::routing::Fallback,
}

/// Routing scope for one admitted manifest's frozen bindings.
fn case_scope(
    bindings: &neural_stream_memory_ir_core::materialization::ManifestDraft,
) -> neural_stream_memory_ir_core::materialization::routing::Scope {
    neural_stream_memory_ir_core::materialization::routing::Scope {
        request: super::identity(0x30),
        manifest: bindings.identity,
        snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
            epoch: super::identity(19),
            identity: super::identity(0x31),
            policy: bindings.policy,
        },
        task: bindings.task_scope,
        input: super::identity(0x34),
        cohort: super::identity(0x35),
        budget: super::identity(0x36),
        tensor_limit_bytes: 256,
    }
}

/// Reviewed dependency admissions for one admitted manifest.
fn dependency_observations(
    bindings: &neural_stream_memory_ir_core::materialization::ManifestDraft,
) -> Vec<neural_stream_memory_ir_core::materialization::DependencyObservation> {
    bindings
        .sources
        .iter()
        .map(
            |source| neural_stream_memory_ir_core::materialization::DependencyObservation {
                artifact: source.artifact.clone(),
                content: source.content,
                status: neural_stream_memory_ir_core::materialization::DependencyStatus::Admitted,
            },
        )
        .collect()
}

/// Construct the routing case for one supplied lifecycle status.
pub fn routing_case(
    manifest: neural_stream_memory_ir_core::materialization::AdapterManifest,
    lifecycle: Lifecycle,
) -> RoutingCase {
    let bindings = manifest.bindings();
    let scope = case_scope(bindings);
    let evidence = neural_stream_memory_ir_core::materialization::routing::Evidence {
        scope,
        status: lifecycle.status,
        promotion: super::identity(0x32),
        verification: bindings.verification_report,
        verified: true,
        tensor: bindings.tensor,
        fenced: lifecycle.is_fenced,
        disable_verified: true,
    };
    let fallback = neural_stream_memory_ir_core::materialization::routing::Fallback {
        scope,
        binding: bindings.fallback,
        admitted: true,
    };
    let authority = neural_stream_memory_ir_core::materialization::routing::Authority {
        scope,
        decision: super::identity(0x33),
        adapter_allowed: true,
        fallback: Some(fallback.binding),
        observed_at: 10,
        current_time: 11,
        valid_until: 20,
    };
    let request = neural_stream_memory_ir_core::materialization::routing::Request {
        scope,
        current: neural_stream_memory_ir_core::materialization::RemediationContext {
            base_model: bindings.base_model,
            evidence_set: bindings.evidence_set,
            compiler: bindings.compiler,
            policy: bindings.policy,
            coordinator: bindings.coordinator,
            dependencies: dependency_observations(bindings),
        },
        reevaluation: None,
        exact_memory_override: lifecycle.is_exact_memory,
    };
    let case = RoutingCase {
        manifest,
        request,
        evidence,
        authority,
        fallback,
    };
    assert_eq!(case.request.scope.task, case.evidence.scope.task);
    debug_assert_eq!(case.authority.scope.task, case.fallback.scope.task);
    case
}

/// Start one quiescence session for the frozen manifest.
pub fn quiescence_session(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
) -> Result<neural_stream_memory_ir_core::materialization::quiescence::Session, super::Failure> {
    neural_stream_memory_ir_core::materialization::quiescence::begin(
        manifest,
        neural_stream_memory_ir_core::materialization::quiescence::Request {
            identity: super::identity(0x50),
            snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
                epoch: super::identity(19),
                identity: super::identity(0x31),
                policy: super::identity(12),
            },
            cohort: super::identity(0x52),
            resources: super::identity(0x53),
            budget: super::identity(0x54),
        },
    )
    .map_err(|_error| super::Failure::Binding)
}
