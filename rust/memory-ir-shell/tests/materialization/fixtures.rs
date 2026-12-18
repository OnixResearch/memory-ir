pub type TestResult<T = ()> = Result<T, String>;
pub type Session = neural_stream_memory_ir_core::materialization::quiescence::Session;
pub type Command = neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan;
pub type Step = neural_stream_memory_ir_core::materialization::quiescence::Step;
pub type Effect = neural_stream_memory_ir_core::materialization::quiescence::EffectResult;
pub type Observation = neural_stream_memory_ir_core::materialization::quiescence::Observation;
pub type Permit = neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch;
pub type Facts = neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts;
pub type PortFailure = neural_stream_memory_ir_shell::materialization::PortFailure;
pub type Failure = neural_stream_memory_ir_shell::materialization::Failure;
pub type CoreError = neural_stream_memory_ir_core::materialization::quiescence::Error;

pub const fn id(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

pub fn manifest() -> TestResult<neural_stream_memory_ir_core::materialization::AdapterManifest> {
    let source = neural_stream_memory_ir_core::materialization::SourceDependency {
        artifact: neural_stream_memory_ir_contracts_core::ArtifactId::parse("retained-example")
            .map_err(|error| format!("{error:?}"))?,
        content: id(4),
        role: neural_stream_memory_ir_core::materialization::SourceRole::Internalized,
    };
    let draft = neural_stream_memory_ir_core::materialization::ManifestDraft {
        identity: id(1),
        base_model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(id(2)),
        evidence_set: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(id(3)),
        sources: vec![source],
        derivation: neural_stream_memory_ir_core::materialization::Derivation::Trained(
            neural_stream_memory_ir_core::materialization::TrainingBinding {
                semantic_inputs: id(5),
                code: id(6),
                optimizer: id(7),
                seed_policy: id(8),
            },
        ),
        tensor: neural_stream_memory_ir_core::materialization::TensorBinding {
            delta: id(9),
            format: id(10),
            bytes: 64,
        },
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(id(11)),
        policy: id(12),
        verification_report: id(13),
        task_scope: id(14),
        fallback: neural_stream_memory_ir_core::materialization::FallbackBinding {
            kind: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            identity: id(15),
            disable_verification: id(16),
        },
        coordinator: None,
    };
    assert_eq!(draft.sources.len(), 1);
    assert!(draft.tensor.bytes > 0);
    neural_stream_memory_ir_core::materialization::admit_manifest(draft)
        .map_err(|error| format!("{error:?}"))
}

pub fn session() -> TestResult<Session> {
    neural_stream_memory_ir_core::materialization::quiescence::begin(
        &manifest()?,
        neural_stream_memory_ir_core::materialization::quiescence::Request {
            identity: id(30),
            snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
                epoch: id(31),
                identity: id(32),
                policy: id(33),
            },
            cohort: id(34),
            resources: id(35),
            budget: id(36),
        },
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn command(state: &Session) -> TestResult<Command> {
    state
        .command()
        .ok_or_else(|| "expected pending command".into())
}

pub fn facts(command: Command) -> Facts {
    Facts {
        command,
        snapshot: command.scope.request.snapshot,
        decision: id(40),
        allowed: true,
        observed_at: 100,
        current_time: 100,
        valid_until: 110,
    }
}
