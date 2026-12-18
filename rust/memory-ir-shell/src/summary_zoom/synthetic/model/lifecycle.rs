use super::*;

impl Resident {
    pub(super) fn read_owned_line(
        &mut self,
        deadline: super::super::clock::MonotonicStamp,
    ) -> Result<Vec<u8>, Error> {
        let mut stdout = self.stdout.take().ok_or(Error::Unavailable)?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let worker = std::thread::spawn(move || {
            let result = read_line_bounded(&mut stdout);
            if sender.send((result, stdout)).is_err() {
                eprintln!("owned model reader finished after deadline");
            }
        });
        let now = match super::super::clock::monotonic_now() {
            Ok(now) => now,
            Err(_) => {
                return self.abort_read(worker);
            }
        };
        let remaining = deadline.saturating_duration_since(now);
        match receiver.recv_timeout(remaining) {
            Ok((result, stdout)) => {
                worker.join().map_err(|_| Error::Unavailable)?;
                self.stdout = Some(stdout);
                result
            }
            Err(_) => self.abort_read(worker),
        }
    }

    fn abort_read(&mut self, worker: std::thread::JoinHandle<()>) -> Result<Vec<u8>, Error> {
        self.usable = false;
        stop_owned_group(&mut self.child);
        self.terminated_group = true;
        // A descriptor inherited outside the group must not turn a bounded
        // read deadline into an unbounded join. The worker cannot publish.
        drop(worker);
        Err(Error::Unavailable)
    }

    /// Pin the reviewed entrypoint and interpreter, both before spawn and
    /// after the sidecar's claimed ready response; caller-selected arbitrary
    /// Python code cannot mint a model receipt.
    pub(in crate::summary_zoom::synthetic) fn verified_entrypoints(
        python: &std::path::Path,
        script: &std::path::Path,
    ) -> Result<(std::path::PathBuf, std::path::PathBuf), Error> {
        let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or(Error::Binding)?;
        if checkout != std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE)
            || checkout
                .canonicalize()
                .map_err(|_| Error::Binding)?
                .as_path()
                != checkout
        {
            return Err(Error::Binding);
        }
        let reviewed_script = checkout.join("tools/summary_zoom_ollama_v3.py");
        super::super::run::trusted_parent_chain(reviewed_script.parent().ok_or(Error::Binding)?)
            .map_err(|_| Error::Binding)?;
        if script != reviewed_script.as_path() {
            return Err(Error::Binding);
        }
        let sidecar_sha256 =
            super::validation::committed_sidecar_sha256(checkout, &reviewed_script)?;
        Ok((
            verified_file(python, std::path::Path::new(PYTHON_PATH), PYTHON_SHA256)?,
            verified_file(script, &reviewed_script, &sidecar_sha256)?,
        ))
    }

    /// Starts the private sidecar for one partition. A fresh development store
    /// must be empty; reuse requires an existing nonempty canonical store,
    /// independently verified by the child before any model request. The
    /// caller binds reuse to the prior partition's observed store identity.
    pub fn new(
        python: &std::path::Path,
        script: &std::path::Path,
        private_models: &std::path::Path,
        reuse: bool,
    ) -> Result<Self, Error> {
        let ready_deadline = super::super::clock::monotonic_now()
            .map_err(|_| Error::Unavailable)?
            .checked_add(std::time::Duration::from_secs(720))
            .ok_or(Error::Unavailable)?;
        let (python, script) = Self::verified_entrypoints(python, script)?;
        let canonical = validated_store(private_models, reuse)?;
        let mut result = Self::spawn_child(&python, &script, &canonical, reuse)?;
        let line = result.read_owned_line(ready_deadline)?;
        let ready: Ready<'_> = serde_json::from_slice(&line).map_err(|_| Error::Binding)?;
        Self::verified_entrypoints(&python, &script)?;
        verify_ready_protocol(&ready)?;
        verify_ready_artifacts(&ready)?;
        verify_listener(&ready)?;
        result.listener_pid = ready.listener_pid;
        result.listener_port = ready.listener_port;
        result.usable = true;
        Ok(result)
    }

    fn spawn_child(
        python: &std::path::Path,
        script: &std::path::Path,
        canonical: &std::path::Path,
        reuse: bool,
    ) -> Result<Self, Error> {
        let mut child = std::process::Command::new(python)
            .arg("-I")
            .arg("-u")
            .arg(script)
            .arg("--sidecar")
            .arg("--models")
            .arg(canonical)
            .args(if reuse { &["--reuse"][..] } else { &[][..] })
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|_| Error::Unavailable)?;
        let stdin = child.stdin.take().ok_or(Error::Unavailable)?;
        let stdout = child.stdout.take().ok_or(Error::Unavailable)?;
        Ok(Self {
            child,
            stdin: Some(stdin),
            stdout: Some(std::io::BufReader::new(stdout)),
            listener_pid: 0,
            listener_port: ListenerPort(0),
            observations: Vec::new(),
            call_bytes: Vec::new(),
            failed_attempt: None,
            sidecar_error_line: None,
            arm_stopped: false,
            usable: false,
            terminated_group: false,
        })
    }

    /// Retained complete observations, in the same order as the calls whose
    /// prompt and response bytes were kept, length-stopped calls included.
    #[must_use]
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// Exact prompt and response bytes with their observed receipts, without
    /// duplicating receipts in storage; a length-stopped call keeps the bytes
    /// it produced.
    pub fn calls(&self) -> impl ExactSizeIterator<Item = ObservedCall<'_>> + '_ {
        debug_assert_eq!(self.call_bytes.len(), self.observations.len());
        self.call_bytes.iter().zip(self.observations.iter()).map(
            |((input, output), observation)| ObservedCall {
                input,
                output,
                observation,
            },
        )
    }

    /// Last incomplete invocation, if any; a failed bridge cannot be retried.
    #[must_use]
    pub fn failed_attempt(&self) -> Option<&FailedAttempt> {
        self.failed_attempt.as_ref()
    }

    /// PID of the currently owned Python sidecar for process RSS sampling.
    /// The separate Ollama listener PID is retained in every observation.
    #[must_use]
    pub fn sidecar_pid(&self) -> u32 {
        self.child.id()
    }
}

fn validated_store(
    private_models: &std::path::Path,
    reuse: bool,
) -> Result<std::path::PathBuf, Error> {
    validate_store_metadata(private_models)?;
    let is_empty = std::fs::read_dir(private_models)
        .map_err(|_| Error::Binding)?
        .next()
        .transpose()
        .map_err(|_| Error::Binding)?
        .is_none();
    if is_empty == reuse {
        return Err(Error::Binding);
    }
    let canonical = std::fs::canonicalize(private_models).map_err(|_| Error::Binding)?;
    if private_models != canonical.as_path() {
        return Err(Error::Binding);
    }
    Ok(canonical)
}

fn validate_store_metadata(private_models: &std::path::Path) -> Result<(), Error> {
    inspect_store_identity(private_models)?;
    super::super::run::trusted_parent_chain(private_models.parent().ok_or(Error::Binding)?)
        .map_err(|_| Error::Binding)
}

fn inspect_store_identity(private_models: &std::path::Path) -> Result<(), Error> {
    let metadata = std::fs::symlink_metadata(private_models).map_err(|_| Error::Binding)?;
    if !private_models.is_absolute() {
        return Err(Error::Binding);
    }
    if !metadata.is_dir() {
        return Err(Error::Binding);
    }
    if metadata.file_type().is_symlink() {
        return Err(Error::Binding);
    }
    if metadata.permissions().mode() & 0o777 != 0o700 {
        return Err(Error::Binding);
    }
    if std::os::unix::fs::MetadataExt::uid(&metadata) != rustix::process::geteuid().as_raw() {
        return Err(Error::Binding);
    }
    Ok(())
}

const fn verify_ready_protocol(ready: &Ready<'_>) -> Result<(), Error> {
    if !pinned_equal(ready.schema, PROTOCOL.as_bytes()) {
        return Err(Error::Binding);
    }
    if !pinned_equal(ready.kind, b"ready") {
        return Err(Error::Binding);
    }
    if !pinned_equal(ready.model, MODEL.as_bytes()) {
        return Err(Error::Binding);
    }
    Ok(())
}

const fn verify_ready_artifacts(ready: &Ready<'_>) -> Result<(), Error> {
    if !pinned_equal(ready.revision_sha256, REVISION_HEX.as_bytes()) {
        return Err(Error::Binding);
    }
    if !pinned_equal(ready.executable_sha256, EXECUTABLE_HEX.as_bytes()) {
        return Err(Error::Binding);
    }
    if !pinned_equal(ready.manifest_sha256, MANIFEST_HEX.as_bytes()) {
        return Err(Error::Binding);
    }
    Ok(())
}

const fn verify_listener(ready: &Ready<'_>) -> Result<(), Error> {
    if ready.listener_pid == 0 {
        return Err(Error::Binding);
    }
    if ready.listener_port.0 == 0 {
        return Err(Error::Binding);
    }
    if ready.listener_port.0 == 11434 {
        return Err(Error::Binding);
    }
    Ok(())
}

impl Drop for Resident {
    fn drop(&mut self) {
        if self.terminated_group {
            return;
        }
        // Closing stdin normally lets Python stop its own listener. A stuck
        // sidecar cannot hold the 12-minute startup or campaign cap hostage.
        self.stdin = None;
        // Do not reap the group leader before signalling its process group:
        // its PID must not be recycled while Ollama may still be alive.
        std::thread::sleep(std::time::Duration::from_secs(2));
        stop_owned_group(&mut self.child);
    }
}

fn stop_owned_group(child: &mut std::process::Child) {
    let pid = rustix::process::Pid::from_child(child);
    if let Err(error) = rustix::process::kill_process_group(pid, rustix::process::Signal::TERM) {
        eprintln!("owned model process group TERM failed: {error}");
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    if let Err(error) = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL) {
        eprintln!("owned model process group KILL failed: {error}");
    }
    if let Err(error) = child.kill() {
        eprintln!("owned model child kill failed: {error}");
    }
    if let Err(error) = child.try_wait() {
        eprintln!("owned model child wait failed: {error}");
    }
}
