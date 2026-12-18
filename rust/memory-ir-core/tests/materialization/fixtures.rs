pub type TestResult<T = ()> = Result<T, String>;
pub type Draft = neural_stream_memory_ir_core::materialization::ManifestDraft;
pub type Manifest = neural_stream_memory_ir_core::materialization::AdapterManifest;
pub type Snapshot = neural_stream_memory_ir_core::materialization::RemediationContext;
pub type Cause = neural_stream_memory_ir_core::materialization::RemediationCause;
pub type Status = neural_stream_memory_ir_core::materialization::DependencyStatus;
pub type Action = neural_stream_memory_ir_core::materialization::RemediationAction;
pub type Failure = neural_stream_memory_ir_core::materialization::Error;

pub const fn identity(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

pub fn source(
    name: &str,
    content: u8,
) -> TestResult<neural_stream_memory_ir_core::materialization::SourceDependency> {
    sourced(
        name,
        content,
        neural_stream_memory_ir_core::materialization::SourceRole::Internalized,
    )
}

pub fn read_at_inference(
    name: &str,
    content: u8,
) -> TestResult<neural_stream_memory_ir_core::materialization::SourceDependency> {
    sourced(
        name,
        content,
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference,
    )
}

fn sourced(
    name: &str,
    content: u8,
    role: neural_stream_memory_ir_core::materialization::SourceRole,
) -> TestResult<neural_stream_memory_ir_core::materialization::SourceDependency> {
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
        .map_err(|error| format!("{error:?}"))?;
    Ok(
        neural_stream_memory_ir_core::materialization::SourceDependency {
            artifact,
            content: identity(content),
            role,
        },
    )
}

pub fn draft() -> TestResult<Draft> {
    Ok(Draft {
        identity: identity(1),
        base_model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(identity(2)),
        evidence_set: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(identity(
            3,
        )),
        sources: vec![source("evidence-a", 4)?, source("evidence-b", 5)?],
        derivation: neural_stream_memory_ir_core::materialization::Derivation::Trained(
            neural_stream_memory_ir_core::materialization::TrainingBinding {
                semantic_inputs: identity(6),
                code: identity(7),
                optimizer: identity(8),
                seed_policy: identity(9),
            },
        ),
        tensor: neural_stream_memory_ir_core::materialization::TensorBinding {
            delta: identity(10),
            format: identity(11),
            bytes: 64,
        },
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(identity(12)),
        policy: identity(13),
        verification_report: identity(14),
        task_scope: identity(15),
        fallback: neural_stream_memory_ir_core::materialization::FallbackBinding {
            kind: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            identity: identity(16),
            disable_verification: identity(17),
        },
        coordinator: Some(
            neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                action_protocol: identity(18),
                repository_epoch: identity(19),
            },
        ),
    })
}

pub fn admit(input: Draft) -> TestResult<Manifest> {
    neural_stream_memory_ir_core::materialization::admit_manifest(input)
        .map_err(|error| format!("{error:?}"))
}

/// A zero-label direct edit of `draft()` that probed `evidence-a`.
pub fn edit_draft() -> TestResult<Draft> {
    let mut input = draft()?;
    input.derivation = neural_stream_memory_ir_core::materialization::Derivation::DirectEdit(
        neural_stream_memory_ir_core::materialization::EditBinding {
            editor: identity(20),
            transcript: identity(21),
            probe_set: source("evidence-a", 4)?.artifact,
            label_inputs: None,
            probe_budget: neural_stream_memory_ir_core::materialization::ProbeBudget {
                forward_passes: 50,
                code_runs: 25,
            },
            edited_coordinates: neural_stream_memory_ir_core::materialization::EditedCoordinates {
                identity: identity(22),
                nonzero_count: 3_793,
                total_count: 107_745,
            },
            parent: None,
        },
    );
    Ok(input)
}

pub fn training(
    input: &mut Draft,
) -> TestResult<&mut neural_stream_memory_ir_core::materialization::TrainingBinding> {
    match &mut input.derivation {
        neural_stream_memory_ir_core::materialization::Derivation::Trained(binding) => Ok(binding),
        neural_stream_memory_ir_core::materialization::Derivation::DirectEdit(_) => {
            Err("expected a trained derivation".into())
        }
    }
}

pub fn edit(
    input: &mut Draft,
) -> TestResult<&mut neural_stream_memory_ir_core::materialization::EditBinding> {
    match &mut input.derivation {
        neural_stream_memory_ir_core::materialization::Derivation::DirectEdit(binding) => {
            Ok(binding)
        }
        neural_stream_memory_ir_core::materialization::Derivation::Trained(_) => {
            Err("expected a direct edit".into())
        }
    }
}

pub fn manifest() -> TestResult<Manifest> {
    admit(draft()?)
}

pub fn context(manifest: &Manifest) -> Snapshot {
    let input = manifest.bindings();
    assert!(!input.sources.is_empty());
    let current = Snapshot {
        base_model: input.base_model,
        evidence_set: input.evidence_set,
        compiler: input.compiler,
        policy: input.policy,
        coordinator: input.coordinator,
        dependencies: input
            .sources
            .iter()
            .map(
                |item| neural_stream_memory_ir_core::materialization::DependencyObservation {
                    artifact: item.artifact.clone(),
                    content: item.content,
                    status: Status::Admitted,
                },
            )
            .collect(),
    };
    assert_eq!(current.dependencies.len(), input.sources.len());
    current
}

pub fn taint(
    manifest: &Manifest,
    input: &Snapshot,
) -> TestResult<neural_stream_memory_ir_core::materialization::RemediationPlan> {
    match neural_stream_memory_ir_core::materialization::plan_remediation(manifest, input)
        .map_err(|error| format!("{error:?}"))?
    {
        neural_stream_memory_ir_core::materialization::RemediationDecision::Tainted(plan) => {
            Ok(plan)
        }
        neural_stream_memory_ir_core::materialization::RemediationDecision::ReevaluateOnly(_) => {
            Err("expected taint, got re-evaluation".into())
        }
        neural_stream_memory_ir_core::materialization::RemediationDecision::Unchanged => {
            Err("expected taint, got unchanged".into())
        }
    }
}

pub fn reevaluate(
    manifest: &Manifest,
    input: &Snapshot,
) -> TestResult<neural_stream_memory_ir_core::materialization::ReevaluationPlan> {
    match neural_stream_memory_ir_core::materialization::plan_remediation(manifest, input)
        .map_err(|error| format!("{error:?}"))?
    {
        neural_stream_memory_ir_core::materialization::RemediationDecision::ReevaluateOnly(
            plan,
        ) => Ok(plan),
        other => Err(format!("expected re-evaluation, got {other:?}")),
    }
}

pub fn clear_identity(mut input: Draft, index: u8) -> TestResult<(Draft, &'static str)> {
    if index >= 13 {
        return clear_fallback_identity(input, index);
    }
    let empty = identity(0);
    let field = match index {
        0 => {
            input.identity = empty;
            "manifest"
        }
        1 => {
            input.base_model =
                neural_stream_memory_ir_core::patch::ModelIdentity::from_content(empty);
            "base_model"
        }
        2 => {
            input.evidence_set =
                neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(empty);
            "evidence_set"
        }
        3 => {
            training(&mut input)?.semantic_inputs = empty;
            "training.semantic_inputs"
        }
        4 => {
            training(&mut input)?.code = empty;
            "training.code"
        }
        5 => {
            training(&mut input)?.optimizer = empty;
            "training.optimizer"
        }
        6 => {
            training(&mut input)?.seed_policy = empty;
            "training.seed_policy"
        }
        7 => {
            input.tensor.delta = empty;
            "tensor.delta"
        }
        8 => {
            input.tensor.format = empty;
            "tensor.format"
        }
        9 => {
            input.compiler =
                neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(empty);
            "compiler"
        }
        10 => {
            input.policy = empty;
            "policy"
        }
        11 => {
            input.verification_report = empty;
            "verification_report"
        }
        12 => {
            input.task_scope = empty;
            "task_scope"
        }
        _ => return Err("invalid test index".into()),
    };
    assert!(index < 13);
    assert!(!field.is_empty());
    Ok((input, field))
}

pub fn clear_fallback_identity(mut input: Draft, index: u8) -> TestResult<(Draft, &'static str)> {
    match index {
        13 => {
            input.fallback.identity = identity(0);
            Ok((input, "fallback"))
        }
        14 => {
            input.fallback.disable_verification = identity(0);
            Ok((input, "fallback.disable_verification"))
        }
        _ => Err("invalid fallback test index".into()),
    }
}
