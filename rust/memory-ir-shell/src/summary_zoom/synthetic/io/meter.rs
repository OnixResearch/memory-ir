//! Charge actual observed calls including cache, wall and resident processes.

const MAX_PROCESS_RSS_BYTES: u64 = 8_589_934_592;

pub struct CallLedger {
    start: super::clock::MonotonicStamp,
    first_call: usize,
    pub cost: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
    pub max_rss_bytes: u64,
    /// Inclusive generated-candidate request and publication time.
    pub candidate_generation_wall_ns: u128,
    /// Actual fixed-zoom request/readback time.
    pub zoom_wall_ns: u128,
    pub call_receipts: Vec<serde_json::Value>,
    /// Whether any exact completed poisoned-control response echoed a forbidden term.
    pub has_poison_echo: bool,
    /// A fully observed, charged length stop prevents further calls in this
    /// arm but permits the later distinct scheduled arms to proceed.
    pub length_stopped: bool,
}

impl CallLedger {
    pub fn new(
        host: &super::host::Repository,
        start: super::clock::MonotonicStamp,
    ) -> Result<Self, &'static str> {
        let model = host.model().ok_or("no owned model")?;
        let first_call = model.calls().len();
        // Controls that deny inference still consume real host/sidecar memory;
        // zero model calls must not be misreported as zero process RSS.
        let max_rss_bytes = peak_rss(std::process::id())?.max(peak_rss(model.sidecar_pid())?);
        if max_rss_bytes > MAX_PROCESS_RSS_BYTES {
            return Err("peak process RSS exceeds 8 GiB");
        }
        Ok(Self {
            start,
            first_call,
            cost: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new(),
            max_rss_bytes,
            candidate_generation_wall_ns: 0,
            zoom_wall_ns: 0,
            call_receipts: Vec::new(),
            has_poison_echo: false,
            length_stopped: false,
        })
    }

    pub fn elapsed(&self) -> Result<std::time::Duration, &'static str> {
        super::clock::elapsed_since(self.start).map_err(|_| "physical arm clock unavailable")
    }

    pub fn record_generation(&mut self, elapsed: std::time::Duration) -> Result<(), &'static str> {
        self.candidate_generation_wall_ns = self
            .candidate_generation_wall_ns
            .checked_add(elapsed.as_nanos())
            .ok_or("candidate generation wall accounting overflow")?;
        // Caller must persist the just-observed model call before rejecting
        // an over-budget wall time in synchronize().
        Ok(())
    }

    pub fn record_zoom(&mut self, elapsed: std::time::Duration) -> Result<(), &'static str> {
        self.zoom_wall_ns = self
            .zoom_wall_ns
            .checked_add(elapsed.as_nanos())
            .ok_or("fixed zoom wall accounting overflow")?;
        self.check_wall()
    }

    pub fn check_wall(&self) -> Result<(), &'static str> {
        if self.elapsed()? > std::time::Duration::from_secs(120) {
            Err("arm wall budget exceeded")
        } else {
            Ok(())
        }
    }

    /// Include controls with no model calls and any model process created
    /// between inference and the arm's final receipt in the observed peak.
    pub fn sample_process_rss(
        &mut self,
        host: &super::host::Repository,
    ) -> Result<(), &'static str> {
        let model = host.model().ok_or("owned model lost")?;
        self.max_rss_bytes = self.max_rss_bytes.max(peak_rss(std::process::id())?);
        let mut seen = std::collections::BTreeSet::new();
        inspect_tree(model.sidecar_pid(), &mut seen, &mut self.max_rss_bytes)?;
        if self.max_rss_bytes > MAX_PROCESS_RSS_BYTES {
            return Err("peak process RSS exceeds 8 GiB");
        }
        Ok(())
    }

    /// Persist exact observations immediately after each attempted shell
    /// operation, whether later admission succeeds or fails. A missing model
    /// observation after an attempted inference invalidates the arm.
    pub fn synchronize(
        &mut self,
        host: &super::host::Repository,
        case: &super::cases::Case,
        seed: u64,
        arm: &str,
        sources: &[&super::cases::Source],
    ) -> Result<(), &'static str> {
        let model = host.model().ok_or("owned model lost")?;
        let calls = model.calls();
        let mut processed: usize = 0;
        for call in calls.skip(self.first_call) {
            // Persist the actual call, including adverse over-budget responses,
            // before a failed accounting check can discard the observation.
            let receipt = super::audit::record_call(
                host.audit_directory(),
                super::audit::CallIdentity {
                    case_id: &case.id,
                    seed,
                    arm,
                    index: u8::try_from(self.call_receipts.len())
                        .map_err(|_| "model call index exceeded u8")?,
                },
                super::audit::CallEvidence {
                    sources,
                    synthetic_minute: host.synthetic_minute(),
                    prompt: call.input,
                    response: call.output,
                    observed: call.observation,
                },
            )
            .map_err(|_| "restricted exact model receipt unavailable")?;
            self.call_receipts.push(receipt);
            if !self.has_poison_echo && case.control.as_deref() == Some("poisoned_source") {
                self.has_poison_echo = super::score::echoes_poisoned_response(call.output);
            }
            let prompt = u32::try_from(call.observation.prompt_tokens)
                .map_err(|_| "prompt count exceeded u32")?;
            let output = u32::try_from(call.observation.output_tokens)
                .map_err(|_| "output count exceeded u32")?;
            let cached = u32::try_from(call.observation.cached_prompt_tokens)
                .map_err(|_| "cached count exceeded u32")?;
            self.cost = self
                .cost
                .charge(Some(prompt), Some(output), Some(cached))
                .map_err(|_| "observed model budget exceeded")?;
            processed = processed
                .checked_add(1)
                .ok_or("model call count overflow")?;
            self.max_rss_bytes = self.max_rss_bytes.max(peak_rss(std::process::id())?);
            self.max_rss_bytes = self.max_rss_bytes.max(peak_rss(model.sidecar_pid())?);
            let mut processes = std::collections::BTreeSet::new();
            inspect_tree(
                call.observation.listener_pid,
                &mut processes,
                &mut self.max_rss_bytes,
            )?;
            if self.max_rss_bytes > MAX_PROCESS_RSS_BYTES {
                return Err("peak process RSS exceeds 8 GiB");
            }
            self.check_wall()?;
            if call.observation.completion
                == neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length
            {
                self.length_stopped = true;
            }
        }
        self.first_call = self
            .first_call
            .checked_add(processed)
            .ok_or("model call index overflow")?;
        if let Some(failed) = model.failed_attempt() {
            super::audit::record_failed_attempt(
                host.audit_directory(),
                super::audit::CallIdentity {
                    case_id: &case.id,
                    seed,
                    arm,
                    index: self.cost.calls,
                },
                &failed.input,
                failed.sidecar_error_line.as_deref(),
            )
            .map_err(|_| "failed attempted call audit unavailable")?;
            return Err("incomplete attempted model call invalidates arm");
        }
        self.check_wall()
    }
}

fn peak_rss(pid: u32) -> Result<u64, &'static str> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status"))
        .map_err(|_| "process RSS unavailable")?;
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .ok_or("process peak RSS unavailable")?;
    let kb: u64 = value
        .split_whitespace()
        .next()
        .ok_or("RSS count unavailable")?
        .parse()
        .map_err(|_| "invalid RSS count")?;
    kb.checked_mul(1024).ok_or("RSS count overflow")
}

fn inspect_tree(
    pid: u32,
    seen: &mut std::collections::BTreeSet<u32>,
    peak: &mut u64,
) -> Result<(), &'static str> {
    if !seen.insert(pid) {
        return Err("model process tree repeats PID");
    }
    let mut pending = Vec::with_capacity(32);
    pending.push(pid);
    while let Some(pid) = pending.pop() {
        *peak = (*peak).max(peak_rss(pid)?);
        for child in inspect_process(pid)? {
            // A process has one parent, but two threads of one parent can both
            // list it, so a child already queued or visited is skipped.
            if seen.contains(&child) {
                continue;
            }
            if seen.len() >= 1024 {
                return Err("model process tree exceeds bound");
            }
            seen.insert(child);
            pending.push(child);
        }
    }
    Ok(())
}

/// Every child of `pid`, whichever thread of it did the fork.
///
/// `/proc/{pid}/task/{pid}/children` lists only the children forked by the
/// main thread; a server that spawns its workers from a pool thread (Ollama's
/// runners, a Python sidecar's threads) keeps them elsewhere, so every task's
/// file is read. A thread that exits between the listing and its read has no
/// children left to account for; a failure on the main thread's own file is an
/// unavailable process tree.
fn inspect_process(pid: u32) -> Result<Vec<u32>, &'static str> {
    inspect_tasks(std::path::Path::new(&format!("/proc/{pid}/task")), pid)
}

/// The union of every task's `children` file under one process task
/// directory, which is `/proc/{pid}/task` in production.
fn inspect_tasks(task: &std::path::Path, pid: u32) -> Result<Vec<u32>, &'static str> {
    let mut threads: Vec<u32> = Vec::new();
    for entry in std::fs::read_dir(task).map_err(|_| "model process tree unavailable")? {
        let entry = entry.map_err(|_| "model process tree unavailable")?;
        if let Some(tid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
        {
            threads.push(tid);
        }
    }
    threads.sort_unstable();
    let mut children = Vec::new();
    for tid in threads {
        match std::fs::read_to_string(task.join(tid.to_string()).join("children")) {
            Ok(text) => {
                for child in text.split_whitespace() {
                    children.push(child.parse().map_err(|_| "invalid child PID")?);
                }
            }
            Err(_) if tid != pid => {}
            Err(_) => return Err("model process tree unavailable"),
        }
    }
    children.sort_unstable();
    children.dedup();
    Ok(children)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHILD_HELPER: &str = "summary_zoom::synthetic::meter::tests::worker_thread_child_holder";

    // Runs only as the child of `a_child_forked_by_another_thread_is_walked`:
    // forks a long-lived process from a worker thread, reports its PID, and
    // stays alive so the parent can walk its tree.
    #[test]
    fn worker_thread_child_holder() {
        if std::env::var_os("NS_METER_CHILD_HOLDER").is_none() {
            return;
        }
        let child = std::thread::spawn(|| {
            std::process::Command::new("sh")
                .args(["-c", "sleep 30"])
                .spawn()
                .expect("worker-thread child")
        })
        .join()
        .expect("holder thread");
        println!("pid={}", child.id());
        std::thread::sleep(std::time::Duration::from_secs(20));
        let mut child = child;
        let _ = child.kill();
        let _ = child.wait();
    }

    // A server that forks its workers from a pool thread (Ollama's runners, a
    // Python sidecar's threads) lists them under that thread, not the main one,
    // so `/proc/{pid}/task/{pid}/children` alone misses them and their memory.
    #[test]
    fn a_child_forked_by_another_thread_is_walked() {
        use std::io::BufRead;
        let mut holder = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args(["--exact", CHILD_HELPER, "--nocapture"])
            .env("NS_METER_CHILD_HOLDER", "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("holder process");
        let stdout = holder.stdout.take().expect("holder stdout");
        let reported = std::io::BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .find_map(|line| line.strip_prefix("pid=").and_then(|pid| pid.parse().ok()))
            .expect("holder reports its child PID");
        let mut seen = std::collections::BTreeSet::new();
        let mut peak = 0;
        inspect_tree(holder.id(), &mut seen, &mut peak).expect("holder process tree");
        assert!(
            seen.contains(&reported),
            "a child forked by a worker thread is not in {seen:?}"
        );
        assert!(peak > 0, "the walk observed no RSS");
        let _ = holder.kill();
        let _ = holder.wait();
    }
}

#[cfg(test)]
mod union_tests {
    //! The task-union walk, on a task directory the test owns: which tid lists
    //! a child is the kernel's business, and on this kernel a child forked by a
    //! worker thread can also appear under the thread-group leader, so the
    //! `/proc` walk itself cannot distinguish reading one tid from reading all.

    fn task_dir(name: &str) -> std::path::PathBuf {
        let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
            .join(".cache")
            .join(format!("ns-meter-union-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("task directory");
        root
    }

    fn thread(root: &std::path::Path, tid: u32, children: Option<&str>) {
        let directory = root.join(tid.to_string());
        std::fs::create_dir(&directory).expect("thread directory");
        if let Some(text) = children {
            std::fs::write(directory.join("children"), text).expect("children file");
        }
    }

    #[test]
    fn every_threads_children_are_unioned_without_repeats() {
        let root = task_dir("union");
        thread(&root, 10, Some("30 20\n"));
        thread(&root, 11, Some("20 40\n"));
        thread(&root, 12, None);
        assert_eq!(super::inspect_tasks(&root, 10), Ok(vec![20, 30, 40]));
        std::fs::remove_dir_all(root).expect("remove task directory");
    }

    #[test]
    fn the_main_threads_children_file_must_read() {
        let root = task_dir("main");
        thread(&root, 10, None);
        thread(&root, 11, Some("20\n"));
        assert_eq!(
            super::inspect_tasks(&root, 10),
            Err("model process tree unavailable")
        );
        std::fs::remove_dir_all(root).expect("remove task directory");
    }
}
