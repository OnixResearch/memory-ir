// Frozen test admission only: real child effects do not authenticate these facts.
#[derive(Default)]
pub struct State {
    pub events: Vec<&'static str>,
    pub is_quarantined: bool,
}

pub struct Admission {
    pub current: neural_stream_memory_ir_shell::materialization::training::execution::Admitted,
    pub leased: neural_stream_memory_ir_shell::materialization::training::execution::Admitted,
    pub fail_current: Option<super::native_fixture::PortFailure>,
    pub fail_acquire: Option<super::native_fixture::PortFailure>,
    pub fail_complete: Option<super::native_fixture::PortFailure>,
    pub cancel_on_acquire: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub state: std::rc::Rc<std::cell::RefCell<State>>,
}

pub struct Lease {
    admitted: neural_stream_memory_ir_shell::materialization::training::execution::Admitted,
    failure: Option<super::native_fixture::PortFailure>,
    state: std::rc::Rc<std::cell::RefCell<State>>,
    is_complete: bool,
}

impl neural_stream_memory_ir_shell::materialization::training::execution::InputLease for Lease {
    fn admission(
        &self,
    ) -> neural_stream_memory_ir_shell::materialization::training::execution::Admitted {
        self.admitted
    }
    fn complete(
        &mut self,
        completion: neural_stream_memory_ir_shell::materialization::training::execution::Completion,
    ) -> Result<(), super::native_fixture::PortFailure> {
        assert!(!self.is_complete);
        assert_eq!(self.state.borrow().events.last(), Some(&"acquire"));
        let label = match completion {
            neural_stream_memory_ir_shell::materialization::training::execution::Completion::Captured => "captured",
            neural_stream_memory_ir_shell::materialization::training::execution::Completion::NotStarted => "not-started",
            neural_stream_memory_ir_shell::materialization::training::execution::Completion::Uncertain => "uncertain",
        };
        let mut state = self.state.borrow_mut();
        state.events.push(label);
        state.is_quarantined = label == "uncertain" || self.failure.is_some();
        self.is_complete = true;
        self.failure.map_or(Ok(()), Err)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut state = self.state.borrow_mut();
        state.events.push("drop");
        if !self.is_complete {
            state.is_quarantined = true;
        }
    }
}

impl neural_stream_memory_ir_shell::materialization::training::execution::AdmissionPort
    for Admission
{
    type Lease = Lease;
    fn current(
        &mut self,
        _plan: &super::native_fixture::Plan,
        _target: neural_stream_memory_ir_shell::materialization::training::execution::Target,
    ) -> Result<
        neural_stream_memory_ir_shell::materialization::training::execution::Admitted,
        super::native_fixture::PortFailure,
    > {
        self.state.borrow_mut().events.push("current");
        self.fail_current.map_or(Ok(self.current), Err)
    }
    fn acquire(
        &mut self,
        _permit: &neural_stream_memory_ir_core::materialization::training::execution::Permit,
        _target: neural_stream_memory_ir_shell::materialization::training::execution::Target,
    ) -> Result<Lease, super::native_fixture::PortFailure> {
        self.state.borrow_mut().events.push("acquire");
        self.fail_acquire.map_or(Ok(()), Err)?;
        if let Some(flag) = &self.cancel_on_acquire {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        Ok(Lease {
            admitted: self.leased,
            failure: self.fail_complete,
            state: std::rc::Rc::clone(&self.state),
            is_complete: false,
        })
    }
}

pub fn admission(
    case: &super::native_fixture::Case,
    context: &neural_stream_memory_ir_shell::materialization::training::native::Context,
) -> Admission {
    let draft = case.plan.request().bindings();
    assert_eq!(case.scope.training, case.plan.binding());
    assert_eq!(context.target().scope, case.scope);
    let admitted = neural_stream_memory_ir_shell::materialization::training::execution::Admitted {
        target: context.target(),
        facts: neural_stream_memory_ir_core::materialization::training::execution::Facts {
            scope: case.scope,
            build: draft.build,
            outputs: draft.output,
            approved_limits: draft.limits,
            inputs_verified: true,
            purpose:
                neural_stream_memory_ir_core::materialization::training::execution::Purpose::Execute,
            profile: draft.services.authority_scope,
            decision: super::training_fixtures::id(70),
            allowed: true,
            observed_at: 101,
            now: 101,
            valid_until: 110,
        },
    };
    Admission {
        current: admitted,
        leased: admitted,
        fail_current: None,
        fail_acquire: None,
        fail_complete: None,
        cancel_on_acquire: None,
        state: std::rc::Rc::new(std::cell::RefCell::new(State::default())),
    }
}

pub fn selection(
    case: &super::native_fixture::Case,
    argv: &[&str],
) -> super::native_fixture::TestResult<animus_runtime::authoritative_completion::AgentCheckSelection>
{
    let argv = argv
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<Vec<_>>();
    selection_with(&case.plan, "fixture", &argv, 1, true)
}

pub fn selection_with(
    plan: &super::native_fixture::Plan,
    check_id: &str,
    argv: &[String],
    check_count: usize,
    local_process_available: bool,
) -> super::native_fixture::TestResult<animus_runtime::authoritative_completion::AgentCheckSelection>
{
    let subject = blake3::Hash::from_bytes(plan.binding().digest_bytes())
        .to_hex()
        .to_string();
    let check_ids = (0..check_count)
        .map(|index| {
            if index == 0 {
                check_id.to_owned()
            } else {
                format!("{check_id}-{index}")
            }
        })
        .collect::<Vec<_>>();
    let checks = check_ids
        .iter()
        .map(|id| {
            serde_json::json!({
                "check_id": id, "profile": "owned-executor-fixture", "argv": argv,
                "affected_paths": ["research"], "affected_crates": [], "affected_surfaces": ["research"],
                "prerequisites": [], "capability": "local-process", "tier": "quick", "risk": "low",
                "timeout_class": "short", "output_budget_class": "small", "expected_artifacts": ["target/fixture"],
                "reproduction": {"argv": argv, "working_root": "<repository-root>"},
                "documentation_refs": ["README.md"], "positive_contract": "README.md", "negative_contract": "README.md"
            })
        })
        .collect::<Vec<_>>();
    let changed_artifacts = check_ids
        .iter()
        .map(|id| {
            serde_json::json!({
                "path": format!("research/{id}"), "surface": "research", "content_hash": subject
            })
        })
        .collect::<Vec<_>>();
    let available_capabilities = if local_process_available {
        vec![animus_runtime::authoritative_completion::CheckCapability::LocalProcess]
    } else {
        vec![]
    };
    let value = serde_json::json!({
        "schema": "animus.agent-check-registry.v1", "repository_id": "onixresearch/neural-stream",
        "registry_id": "owned-executor-fixture", "supported_cairn_schema": "cairn.agent-completion.v2",
        "cairn_policy_hash": animus_runtime::authoritative_completion::PINNED_CAIRN_POLICY_HASH,
        "fallback_check_ids": check_ids, "checks": checks
    });
    let registry = animus_std::parse_agent_check_registry_json(&value.to_string())
        .map_err(|error| format!("{error:?}"))?;
    let selection = animus_runtime::authoritative_completion::select_required_agent_checks(
        animus_runtime::authoritative_completion::AgentCheckSelectionRequest {
            registry: &registry,
            changed_artifacts: &changed_artifacts
                .iter()
                .map(
                    |artifact| animus_runtime::authoritative_completion::ChangedArtifactDraft {
                        path: artifact["path"].as_str().expect("fixture path"),
                        surface: artifact["surface"].as_str().expect("fixture surface"),
                        content_hash: artifact["content_hash"].as_str().expect("fixture hash"),
                    },
                )
                .collect::<Vec<_>>(),
            available_capabilities: &available_capabilities,
            maximum_tier: animus_runtime::authoritative_completion::CheckTier::Quick,
            final_subject_hash: &subject,
        },
    );
    Ok(selection)
}

pub fn context(
    case: &super::native_fixture::Case,
    root: &std::path::Path,
    argv: &[&str],
    timeout_ms: u64,
    stdout_bytes: u32,
) -> super::native_fixture::TestResult<
    neural_stream_memory_ir_shell::materialization::training::native::Context,
> {
    let selection = selection(case, argv)?;
    let config = configuration(root, argv, timeout_ms, stdout_bytes);
    neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        config, selection, case.scope,
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn configuration(
    root: &std::path::Path,
    argv: &[&str],
    timeout_ms: u64,
    stdout_bytes: u32,
) -> animus_std_check_exec::BoundedCheckExecutorConfig {
    animus_std_check_exec::BoundedCheckExecutorConfig {
        repository_root: root.into(),
        home: root.into(),
        temporary_directory: root.into(),
        executable_search_path: vec![std::path::PathBuf::from(env!("NS_NATIVE_TEST_BIN"))],
        allowed_checks: vec![animus_std_check_exec::AllowedCheck {
            check_id: "fixture".into(),
            argv: argv.iter().map(|arg| (*arg).to_owned()).collect(),
            budget: animus_std_check_exec::CheckExecutionBudget {
                timeout_ms,
                stdout_max_bytes: usize::try_from(stdout_bytes)
                    .expect("test bound fits host usize"),
                stderr_max_bytes: 64,
                poll_interval_ms: 5,
                teardown_timeout_ms: 500,
            },
        }],
    }
}

pub fn appending_context(
    case: &super::native_fixture::Case,
    root: &std::path::Path,
) -> super::native_fixture::TestResult<
    neural_stream_memory_ir_shell::materialization::training::native::Context,
> {
    let marker = root.join("executions");
    let name = marker.to_str().ok_or("UTF-8 marker")?;
    let output = format!("of={name}");
    let argv = [
        "dd",
        "if=/dev/zero",
        &output,
        "oflag=append",
        "conv=notrunc",
        "bs=1",
        "count=1",
        "status=none",
    ];
    assert!(argv.contains(&"oflag=append"));
    assert!(argv.contains(&"conv=notrunc"));
    context(case, root, &argv, 1000, 64)
}

pub fn executor(
    context: neural_stream_memory_ir_shell::materialization::training::native::Context,
    admission: Admission,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> super::native_fixture::TestResult<
    neural_stream_memory_ir_shell::materialization::training::native::Executor<Admission>,
> {
    neural_stream_memory_ir_shell::materialization::training::native::Executor::new(
        context,
        admission,
        cancellation,
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn cancellation() -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))
}
