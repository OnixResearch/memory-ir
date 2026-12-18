/// Exact configured invocation. Its record identity is not source authenticity.
pub struct Context {
    pub(super) configuration: animus_std_check_exec::BoundedCheckExecutorConfig,
    pub(super) selection: animus_runtime::authoritative_completion::AgentCheckSelection,
    pub(super) target: super::super::execution::Target,
    record: Vec<u8>,
}

impl Context {
    /// Retain one exact check and bounded configuration, without executing it.
    pub fn new(
        configuration: animus_std_check_exec::BoundedCheckExecutorConfig,
        selection: animus_runtime::authoritative_completion::AgentCheckSelection,
        scope: neural_stream_memory_ir_core::materialization::build::Scope,
    ) -> Result<Self, super::Failure> {
        if configuration.allowed_checks.len() != 1
            || selection.required_checks().len() != 1
            || !selection.blockers().is_empty()
        {
            return Err(super::Failure::Configuration);
        }
        let allowed = &configuration.allowed_checks[0];
        let selected = &selection.required_checks()[0];
        if allowed.check_id != selected.check_id() || allowed.argv != selected.command() {
            return Err(super::Failure::Configuration);
        }
        let subject = blake3::Hash::from_bytes(scope.training.digest_bytes()).to_hex();
        if selection.final_subject_hash() != subject.as_str() {
            return Err(super::Failure::Binding);
        }
        let record = encode(&configuration, &selection)?;
        let descriptor = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(&record).as_bytes(),
        );
        debug_assert!(!record.is_empty());
        debug_assert!(record.len() <= 65_536);
        Ok(Self {
            configuration,
            selection,
            target: super::super::execution::Target { scope, descriptor },
            record,
        })
    }

    /// Exact lookup target for independently retained admission evidence.
    #[must_use]
    pub const fn target(&self) -> super::super::execution::Target {
        self.target
    }

    /// Opaque inspection bytes, not canonical native derivation or authority.
    /// Arguments may contain secrets. Do not publish this record by default.
    #[must_use]
    pub fn record(&self) -> &[u8] {
        &self.record
    }
}

fn path(value: &std::path::Path) -> Result<&str, super::Failure> {
    let text = value.to_str().ok_or(super::Failure::Configuration)?;
    if !value.is_absolute() || text.len() > 4096 || text.contains('\0') {
        return Err(super::Failure::Configuration);
    }
    Ok(text)
}

fn encode(
    config: &animus_std_check_exec::BoundedCheckExecutorConfig,
    selection: &animus_runtime::authoritative_completion::AgentCheckSelection,
) -> Result<Vec<u8>, super::Failure> {
    let allowed = &config.allowed_checks[0];
    if allowed.argv.is_empty()
        || allowed.argv.len() > 64
        || config.executable_search_path.len() > 64
    {
        return Err(super::Failure::Configuration);
    }
    if allowed.check_id.len() > 128
        || allowed
            .argv
            .iter()
            .any(|arg| arg.len() > 4096 || arg.contains('\0'))
    {
        return Err(super::Failure::Configuration);
    }
    let paths = config
        .executable_search_path
        .iter()
        .map(|item| path(item))
        .collect::<Result<Vec<_>, _>>()?;
    let budget = allowed.budget;
    let value = serde_json::json!({
        "schema": "neural-stream.selected-execution-context.v1",
        "host_revision": "eff17736a6330cfe8f5d8fec2d986b65ff885f8d",
        "root": path(&config.repository_root)?, "home": path(&config.home)?,
        "temporary": path(&config.temporary_directory)?, "path": paths,
        "check": {"id": allowed.check_id, "argv": allowed.argv,
            "timeout_ms": budget.timeout_ms, "stdout_max_bytes": budget.stdout_max_bytes,
            "stderr_max_bytes": budget.stderr_max_bytes, "poll_interval_ms": budget.poll_interval_ms,
            "teardown_timeout_ms": budget.teardown_timeout_ms},
        "registry": selection.registry_hash(), "selection": selection.selection_hash(),
        "policy": selection.policy_hash(), "subject": selection.final_subject_hash()
    });
    let bytes = serde_json::to_vec(&value).map_err(|_error| super::Failure::Configuration)?;
    if bytes.len() > 65_536 {
        return Err(super::Failure::Configuration);
    }
    debug_assert!(bytes.starts_with(b"{"));
    debug_assert!(bytes.ends_with(b"}"));
    Ok(bytes)
}
