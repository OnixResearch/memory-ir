//! Creator-registered synthetic TRAIN plans, later completed source episodes,
//! and explicitly scoped cross-episode grants. A prior task's answer is never
//! returned to that same task, question, episode UID, or scenario.

pub mod ipc;

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neural_stream_memory_ir_contracts_core::contracts::{ArtifactFamily, DomainText};
use neural_stream_memory_ir_contracts_core::{
    ArtifactId, ArtifactStatus, ContentIdentity, Sensitivity, ValidTime,
};
use neural_stream_memory_ir_query_core::query::{
    self, AuthorityFacts, Bounds, Field, Filters, Policy,
};
use neural_stream_memory_ir_store_core::store::EpochIdentity;
use serde::{Deserialize, Serialize};

use crate::query::{OperationFailure, Receipt, ReceiptPort, RepositoryPort, ScanObservation};

const FORMAT: &str = "neural-stream.creator-owned-disjoint-train-episodes.v3";
const MAX_EPOCH_BYTES: usize = 1024 * 1024;
const FIELDS: [Field; 5] = [
    Field::Identity,
    Field::Metadata,
    Field::Content,
    Field::Provenance,
    Field::Authority,
];
const MAX_GENERATOR_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SEED_SPAN: u64 = 1_000_000;
const GENERATOR_DEADLINE: Duration = Duration::from_secs(5);

/// Authenticated once by the private creator key, recorded with the first
/// epoch and never broadened. The binary is copied into the owner-private
/// repository and rehashed before every generated-plan admission. The source
/// digest records observed source bytes, not proof of reproducible compilation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorManifest {
    /// BLAKE3 hex of the copied generator artifact.
    pub artifact_blake3: String,
    /// BLAKE3 hex of the source file observed at registration.
    pub source_blake3: String,
    /// Declared generator contract label.
    pub version: String,
    /// First seed admissible from this generator, inclusive.
    pub seed_first: u64,
    /// Last seed admissible from this generator, inclusive.
    pub seed_last: u64,
    /// Declared domain label every admission is checked against.
    pub domain: String,
    /// Declared split label every admission is checked against.
    pub split: String,
    /// Episode UID prefix minted for plans from this generator.
    pub uid_prefix: String,
}

/// A root task and its exact source question, verified at plan registration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    /// Task identity after the registered creator prefix.
    pub task: String,
    /// Agent the generator assigned to the task.
    pub assignee: String,
    /// BLAKE3 hex of the exact source question text.
    pub question_blake3: String,
}

/// A registered, creator-generated TRAIN episode before it can yield any memory.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// Service-minted episode UID.
    pub uid: String,
    /// BLAKE3 hex of the generator manifest this plan was admitted under.
    pub generator_manifest_blake3: String,
    /// BLAKE3 hex of the scenario JSON: the pinned generator's output for the
    /// seed, compact and in the generator's key order, with the creator task
    /// prefix applied.
    pub scenario_blake3: String,
    /// Generator seed the scenario declares.
    pub seed: u64,
    /// Unix nanoseconds at which the service registered the plan.
    pub generated_at_ns: u128,
    /// Root assignments in generator order.
    pub assignments: Vec<Assignment>,
}

/// Actual root completion and outcome, never an asserted teacher label.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    /// Task identity the episode belongs to.
    pub task: String,
    /// Agent that reported the completion.
    pub agent: String,
    /// Observed answer text, bounded at admission.
    pub answer: String,
    /// Correctness reported by the completed run summary.
    pub correct: bool,
}

/// A completed source plan with exact trace digest and observed completion time.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRun {
    /// Episode UID this run completed.
    pub uid: String,
    /// BLAKE3 hex of the complete observed trace text.
    pub trace_blake3: String,
    /// Unix nanoseconds at which the service observed the completion.
    pub completed_at_ns: u128,
    /// One episode per registered root assignment.
    pub episodes: Vec<Episode>,
}

/// An explicitly issued relation from one completed source task to a later
/// different task of an authenticated agent, not a global source grant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// Agent this grant was issued to.
    pub principal: String,
    /// Later episode UID the grant admits.
    pub target_uid: String,
    /// Later task identity the grant admits.
    pub target_task: String,
    /// Completed source episode UID whose answer may be returned.
    pub source_uid: String,
    /// Completed source task whose answer may be returned.
    pub source_task: String,
    /// BLAKE3 hex of the secret issued to this principal.
    pub capability_blake3: String,
    /// Exclusive Unix-seconds expiry of the secret.
    pub valid_until: i64,
}

/// One completed source task withdrawn for every historical epoch/query.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceId {
    /// Episode UID the identifier names.
    pub uid: String,
    /// Task identity the identifier names.
    pub task: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Epoch {
    schema: String,
    parent: Option<String>,
    generator: Option<GeneratorManifest>,
    plans: Vec<Plan>,
    runs: Vec<SourceRun>,
    grants: Vec<Grant>,
    withdrawn: Vec<SourceId>,
    successors: Vec<(SourceId, SourceId)>,
}

/// Private, serialized owner process. Its on-disk epochs are content-addressed,
/// and every presented historical record still needs a fresh current grant.
pub struct Repository {
    root: PathBuf,
    active: Epoch,
    active_id: String,
    next_receipt: u64,
}

fn identity(bytes: &[u8]) -> ContentIdentity {
    ContentIdentity::from_digest(*blake3::hash(bytes).as_bytes())
}
fn hex(value: ContentIdentity) -> String {
    blake3::Hash::from(value.digest_bytes())
        .to_hex()
        .to_string()
}
fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
/// Lower-case hexadecimal digits only, the spelling the service writes; a radix
/// parse would also accept a sign and upper-case digits.
fn is_lower_hex(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
/// A BLAKE3 digest as the service writes it: 64 lower-case hex digits, and never
/// the all-zero value, which stands for an absent identity.
fn is_hash(id: &str) -> bool {
    id.len() == 64 && is_lower_hex(id) && id.bytes().any(|b| b != b'0')
}
fn now_ns() -> Result<u128, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .map_err(|e| e.to_string())
}
fn now_s() -> Result<i64, String> {
    i64::try_from(now_ns()? / 1_000_000_000).map_err(|e| e.to_string())
}
fn private_dir(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(|e| e.to_string())
}
fn immutable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o400)).map_err(|e| e.to_string())?;
    File::open(path.parent().ok_or("no parent")?)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| e.to_string())
}

/// Install one immutable file atomically.
///
/// The bytes are staged under a fresh candidate name in the same directory and
/// renamed into place, so an interrupted write never leaves a partial file
/// under the final name. Callers use this when the final name is derived from
/// the bytes, which makes replacement of an orphaned partial file safe.
fn install_immutable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("no parent")?;
    let name = path.file_name().ok_or("no file name")?.to_string_lossy();
    let staged = parent.join(format!(".{name}.next.{}", hash(&capability()?)));
    let write = || -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o400)).map_err(|e| e.to_string())
    };
    if let Err(error) = write() {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    fs::rename(&staged, path).map_err(|e| e.to_string())?;
    File::open(parent)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| e.to_string())
}

fn epoch_bytes(epoch: &Epoch) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(epoch).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_EPOCH_BYTES {
        return Err("epoch exceeds 1 MiB".into());
    }
    Ok(bytes)
}

/// Open a file this repository wrote, read-only, without following a symlink
/// at its last component or waiting for a writer on a FIFO; the caller checks
/// what the descriptor is.
fn open_persisted(path: &Path) -> Result<File, String> {
    rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map(File::from)
    .map_err(|e| e.to_string())
}

/// Read a file this repository wrote, opened once by `open_persisted`. The
/// descriptor must be a regular file of at most `limit` bytes, and the read
/// stops one byte past `limit`, so a file that grew since, or reports a size
/// below its contents, is refused as well. `refusal` is the caller's error for
/// every one of these.
fn read_persisted(path: &Path, limit: u64, refusal: &str) -> Result<Vec<u8>, String> {
    let file = open_persisted(path)?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(refusal.into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(refusal.into());
    }
    Ok(bytes)
}

/// Hash a creator-supplied generator artifact or source file.
fn file_hash(path: &Path, limit: u64) -> Result<String, String> {
    hash_regular_file(File::open(path).map_err(|e| e.to_string())?, limit)
}

/// Hash the generator copy pinned in this repository, opened by `open_persisted`.
fn pinned_hash(path: &Path) -> Result<String, String> {
    hash_regular_file(open_persisted(path)?, MAX_GENERATOR_BYTES)
}

/// Hash an opened generator artifact or source: a non-empty regular file of at
/// most `limit` bytes.
fn hash_regular_file(mut file: File, limit: u64) -> Result<String, String> {
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > limit {
        return Err("generator artifact/source must be a bounded regular file".into());
    }
    let mut digest = blake3::Hasher::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest.finalize().to_hex().to_string())
}

/// Copy one generator artifact to a fresh candidate path and durably close it.
fn copy_generator(artifact: &Path, destination: &Path) -> Result<(), String> {
    let mut source = File::open(artifact).map_err(|e| e.to_string())?;
    let mut target = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o500)
        .open(destination)
        .map_err(|e| e.to_string())?;
    std::io::copy(&mut source, &mut target).map_err(|e| e.to_string())?;
    target.sync_all().map_err(|e| e.to_string())?;
    fs::set_permissions(destination, fs::Permissions::from_mode(0o500)).map_err(|e| e.to_string())
}

fn terminate_generator(child: &mut Child) {
    // Each generator starts in its own process group, so a shell/helper which
    // inherited stdout is stopped as well. Signal before reaping the group
    // leader to avoid PID reuse; the nonblocking reader has no worker to join.
    let _ = rustix::process::kill_process_group(
        rustix::process::Pid::from_child(child),
        rustix::process::Signal::KILL,
    );
    let _ = child.kill();
    let _ = child.wait();
}

/// Spawn the pinned generator, tolerating a transient `ETXTBSY`.
///
/// The pin's bytes are written once and never rewritten, so an executable-busy
/// refusal can only come from a foreign descriptor still holding the file open
/// for writing: another process with the same repository, or another thread of
/// this process between `fork` and `exec`. Neither changes the pinned bytes, so a
/// bounded retry cannot change the outcome of a generator that would otherwise
/// run.
///
/// The wait backs off from one to 128 milliseconds (about a quarter second in
/// total), which outlasts a scheduler delay on a loaded host while staying far
/// inside the caller's deadline.
fn spawn_pinned_generator(artifact: &Path, seed: u64) -> Result<Child, String> {
    let mut delay_ms = 1_u64;
    loop {
        let spawn = Command::new(artifact)
            .args([
                "scenario",
                "generate",
                "--agents",
                "2",
                "--seed",
                &seed.to_string(),
            ])
            .process_group(0)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        match spawn {
            Ok(child) => return Ok(child),
            Err(error)
                if delay_ms <= 128
                    && error.raw_os_error() == Some(rustix::io::Errno::TXTBSY.raw_os_error()) =>
            {
                std::thread::sleep(Duration::from_millis(delay_ms));
                delay_ms *= 2;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

/// The service is single-threaded, so neither a hung generator nor a stdout/
/// stderr flood may wedge its authority socket or allocate without bound.
fn bounded_generator_output(
    artifact: &Path,
    seed: u64,
    deadline: Duration,
) -> Result<Vec<u8>, String> {
    let mut child = spawn_pinned_generator(artifact, seed)?;
    let mut stdout = child.stdout.take().ok_or("generator stdout unavailable")?;
    let flags = match rustix::fs::fcntl_getfl(&stdout) {
        Ok(flags) => flags,
        Err(error) => {
            terminate_generator(&mut child);
            return Err(error.to_string());
        }
    };
    if let Err(error) = rustix::fs::fcntl_setfl(&stdout, flags | rustix::fs::OFlags::NONBLOCK) {
        terminate_generator(&mut child);
        return Err(error.to_string());
    }
    let mut bytes = Vec::with_capacity(8192);
    let mut buffer = [0u8; 8192];
    let started = Instant::now();
    let mut eof = false;
    loop {
        if started.elapsed() >= deadline {
            terminate_generator(&mut child);
            return Err("generator deadline exceeded".into());
        }
        if eof {
            // A closed stdout is not an exit status; the child has no
            // descriptor to wait on, so its exit is polled briefly.
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(bytes),
                Ok(Some(_)) => return Err("pinned cooperative generator failed".into()),
                Ok(None) => std::thread::sleep(Duration::from_millis(5)),
                Err(error) => {
                    terminate_generator(&mut child);
                    return Err(error.to_string());
                }
            }
        } else {
            // Read whatever the pipe holds without pausing; only an empty
            // pipe waits, in the kernel and never past the deadline.
            match stdout.read(&mut buffer) {
                Ok(0) => eof = true,
                Ok(count) if bytes.len() + count > MAX_EPOCH_BYTES => {
                    terminate_generator(&mut child);
                    return Err("generator stdout exceeded 1 MiB".into());
                }
                Ok(count) => bytes.extend_from_slice(&buffer[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if let Err(error) =
                        await_generator_stdout(&stdout, deadline.saturating_sub(started.elapsed()))
                    {
                        terminate_generator(&mut child);
                        return Err(error);
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => {
                    terminate_generator(&mut child);
                    return Err(error.to_string());
                }
            }
        }
    }
}

/// Blocks until the generator's stdout is readable or closed, or `remaining`
/// passes. A signal ends the wait early; the caller then rechecks its deadline
/// and waits again with the time left.
fn await_generator_stdout(
    stdout: &std::process::ChildStdout,
    remaining: Duration,
) -> Result<(), String> {
    let timeout = rustix::event::Timespec::try_from(remaining).map_err(|e| e.to_string())?;
    let mut readable = [rustix::event::PollFd::new(
        stdout,
        rustix::event::PollFlags::IN,
    )];
    match rustix::event::poll(&mut readable, Some(&timeout)) {
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn reviewed_plan(
    root: &Path,
    manifest: &GeneratorManifest,
    scenario_json: &str,
    task_prefix: &str,
) -> Result<(u64, Vec<Assignment>, String), String> {
    if scenario_json.len() > MAX_EPOCH_BYTES {
        return Err("scenario too large".into());
    }
    if task_prefix.len() > 32
        || !task_prefix
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("invalid creator task namespace".into());
    }
    let scenario: serde_json::Value =
        serde_json::from_str(scenario_json).map_err(|e| e.to_string())?;
    if serde_json::to_string(&scenario).map_err(|e| e.to_string())? != scenario_json {
        return Err("scenario must be canonical generated JSON".into());
    }
    let seed = scenario["seed"].as_u64().ok_or("missing generated seed")?;
    if seed < manifest.seed_first
        || seed > manifest.seed_last
        || manifest.domain != "creator-generated-synthetic-cooperative"
        || manifest.split != "TRAIN"
        || manifest.uid_prefix != "train-"
    {
        return Err("scenario outside creator-owned TRAIN schedule".into());
    }
    let artifact = root.join(format!("generator.{}.bin", manifest.artifact_blake3));
    if pinned_hash(&artifact)? != manifest.artifact_blake3 {
        return Err("pinned generator artifact has changed".into());
    }
    let output = bounded_generator_output(&artifact, seed, GENERATOR_DEADLINE)?;
    let mut generated: serde_json::Value =
        serde_json::from_slice(&output).map_err(|e| e.to_string())?;
    if generated["format"] != "rwkv-clm-swarm-scenario"
        || generated["name"] != "cooperative-2"
        || generated["seed"] != seed
        || generated["agents"]
            .as_array()
            .is_none_or(|agents| agents.len() != 2)
    {
        return Err("reviewed generator produced a non-cooperative plan".into());
    }
    let tasks = generated["tasks"]
        .as_array_mut()
        .ok_or("missing generated tasks")?;
    if tasks.len() != 2 {
        return Err("generator task count differs".into());
    }
    let mut assignments = Vec::with_capacity(tasks.len());
    for (index, task) in tasks.iter_mut().enumerate() {
        let base = task["id"]
            .as_str()
            .ok_or("missing generator task identity")?;
        if base != format!("t{}", index + 1) {
            return Err("unexpected generator task identity".into());
        }
        let id = format!("{task_prefix}{base}");
        let agent = task["assignee"]
            .as_str()
            .ok_or("missing assignee")?
            .to_owned();
        let question = task["question"].as_str().ok_or("missing question")?;
        assignments.push(Assignment {
            task: id.clone(),
            assignee: agent,
            question_blake3: hash(question.as_bytes()),
        });
        task["id"] = id.into();
    }
    // Compare bytes, not JSON values: a value equal to the output with its keys
    // in another order is another encoding, and its hash would register the
    // same generated scenario under a second identity.
    if serde_json::to_string(&generated).map_err(|e| e.to_string())? != scenario_json {
        return Err("scenario differs from pinned creator-owned generator output".into());
    }
    Ok((seed, assignments, hash(scenario_json.as_bytes())))
}

impl Repository {
    /// Return the identity of the active epoch.
    pub fn active_id(&self) -> &str {
        &self.active_id
    }
    /// Return the registered plan for one episode UID, when it exists.
    pub fn plan(&self, uid: &str) -> Option<&Plan> {
        self.active.plans.iter().find(|plan| plan.uid == uid)
    }

    /// Create a new private repository with no imported case store or grants.
    pub fn new(root: &Path) -> Result<Self, String> {
        private_dir(root)?;
        Self::initialize(root)
    }

    /// Lay out an empty repository inside the existing private directory `root`.
    fn initialize(root: &Path) -> Result<Self, String> {
        private_dir(&root.join("epochs"))?;
        private_dir(&root.join("receipts"))?;
        let empty = Epoch {
            schema: FORMAT.into(),
            parent: None,
            generator: None,
            plans: Vec::new(),
            runs: Vec::new(),
            grants: Vec::new(),
            withdrawn: Vec::new(),
            successors: Vec::new(),
        };
        let mut repository = Self {
            root: root.to_owned(),
            active: empty,
            active_id: String::new(),
            next_receipt: 0,
        };
        repository.publish(repository.active.clone())?;
        Ok(repository)
    }

    /// Reopen only an exact active epoch; receipt allocation never reuses an ID.
    pub fn open(root: &Path) -> Result<Self, String> {
        let id = Self::read_active(root)?;
        let epoch = Self::read_epoch(root, &id)?;
        let mut last: Option<u64> = None;
        for entry in fs::read_dir(root.join("receipts")).map_err(|e| e.to_string())? {
            let name = entry.map_err(|e| e.to_string())?.file_name();
            let name = name.to_str().ok_or("invalid receipt name")?;
            let number = name
                .strip_suffix(".json")
                .filter(|hex| hex.len() == 16 && is_lower_hex(hex))
                .and_then(|hex| u64::from_str_radix(hex, 16).ok())
                .ok_or("invalid receipt ID")?;
            last = Some(last.map_or(number, |previous| previous.max(number)));
        }
        let next_receipt = match last {
            Some(last) => last.checked_add(1).ok_or("receipts exhausted")?,
            None => 0,
        };
        Ok(Self {
            root: root.to_owned(),
            active: epoch,
            active_id: id,
            next_receipt,
        })
    }

    /// Read the active pointer, which is one 64-digit epoch digest.
    fn read_active(root: &Path) -> Result<String, String> {
        let bytes = read_persisted(&root.join("active"), 64, "invalid epoch pointer")?;
        String::from_utf8(bytes).map_err(|_| "invalid epoch pointer".into())
    }

    fn read_epoch(root: &Path, id: &str) -> Result<Epoch, String> {
        if !is_hash(id) {
            return Err("invalid epoch pointer".into());
        }
        let bytes = read_persisted(
            &root.join("epochs").join(id),
            MAX_EPOCH_BYTES as u64,
            "epoch content differs",
        )?;
        if hash(&bytes) != id {
            return Err("epoch content differs".into());
        }
        let epoch: Epoch = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if epoch.schema != FORMAT {
            return Err("unrecognized epoch schema".into());
        }
        Ok(epoch)
    }

    fn publish(&mut self, epoch: Epoch) -> Result<String, String> {
        let bytes = epoch_bytes(&epoch)?;
        let id = hash(&bytes);
        let target = self.root.join("epochs").join(&id);
        // The file name is the hash of these bytes, so anything else under that
        // name, other content or anything but a regular file, is an orphan of an
        // interrupted write and no pointer can reference it yet; installing the
        // complete bytes recovers the epoch.
        if read_persisted(&target, MAX_EPOCH_BYTES as u64, "epoch content differs")
            .ok()
            .as_deref()
            != Some(bytes.as_slice())
        {
            install_immutable(&target, &bytes)?;
        }
        // An interrupted pointer candidate is inert. A fresh create_new name
        // permits recovery without deleting unrelated files or trusting a stale one.
        let next = self
            .root
            .join(format!("active.next.{}", hash(&capability()?)));
        immutable(&next, id.as_bytes())?;
        fs::rename(&next, self.root.join("active")).map_err(|e| e.to_string())?;
        File::open(&self.root)
            .and_then(|dir| dir.sync_all())
            .map_err(|e| e.to_string())?;
        self.active = epoch;
        self.active_id = id.clone();
        Ok(id)
    }

    /// Creator-authorized immutable generator manifest, bound to observed
    /// source bytes and an executable copied into this private repository.
    /// No later call can replace or widen this TRAIN registry.
    pub fn register_generator(
        &mut self,
        artifact: &Path,
        source: &Path,
        seed_first: u64,
        seed_last: u64,
    ) -> Result<String, String> {
        if seed_first > seed_last || seed_last - seed_first > MAX_SEED_SPAN {
            return Err("invalid creator seed schedule".into());
        }
        let source_blake3 = file_hash(source, MAX_EPOCH_BYTES as u64)?;
        let artifact_blake3 = file_hash(artifact, MAX_GENERATOR_BYTES)?;
        let installed = self.root.join(format!("generator.{artifact_blake3}.bin"));
        let manifest = GeneratorManifest {
            artifact_blake3,
            source_blake3,
            version: "rwkv-clm cooperative(2)/v1".into(),
            seed_first,
            seed_last,
            domain: "creator-generated-synthetic-cooperative".into(),
            split: "TRAIN".into(),
            uid_prefix: "train-".into(),
        };
        if let Some(existing) = &self.active.generator {
            if existing == &manifest && pinned_hash(&installed)? == manifest.artifact_blake3 {
                return Ok(self.active_id.clone());
            }
            return Err("creator generator registry cannot be replaced or widened".into());
        }
        // Stage the copy under a fresh candidate name and rename it into place.
        // A copy interrupted by a crash or a full disk must not leave a partial
        // file at the install path, where it would wedge every later attempt.
        let staged = self.root.join(format!(
            "generator.{}.next.{}",
            manifest.artifact_blake3,
            hash(&capability()?)
        ));
        if let Err(error) = copy_generator(artifact, &staged) {
            let _ = fs::remove_file(&staged);
            return Err(error);
        }
        if pinned_hash(&staged)? != manifest.artifact_blake3 {
            let _ = fs::remove_file(&staged);
            return Err("generator changed while creator manifest was registered".into());
        }
        // No manifest is registered yet, so anything already at the install
        // path is an orphan of an interrupted copy; the verified bytes replace
        // it atomically rather than being refused.
        fs::rename(&staged, &installed).map_err(|e| e.to_string())?;
        File::open(&self.root)
            .and_then(|dir| dir.sync_all())
            .map_err(|e| e.to_string())?;
        if pinned_hash(&installed)? != manifest.artifact_blake3
            || file_hash(source, MAX_EPOCH_BYTES as u64)? != manifest.source_blake3
        {
            return Err("generator changed while creator manifest was registered".into());
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.generator = Some(manifest);
        self.publish(next)
    }

    /// Register an observed-generator-matched TRAIN scenario *before* running it.
    /// The service, not the caller, mints the unique episode UID and time.
    pub fn register_plan(
        &mut self,
        scenario_json: &str,
        task_prefix: &str,
    ) -> Result<(String, String), String> {
        let generator = self
            .active
            .generator
            .as_ref()
            .ok_or("no creator-owned generator registry")?;
        let (seed, assignments, scenario_blake3) =
            reviewed_plan(&self.root, generator, scenario_json, task_prefix)?;
        let manifest_blake3 = hash(&serde_json::to_vec(generator).map_err(|e| e.to_string())?);
        let generated_at_ns = now_ns()?;
        let mut creator = blake3::Hasher::new();
        creator.update(scenario_json.as_bytes());
        creator.update(&capability()?);
        creator.update(&generated_at_ns.to_le_bytes());
        let uid = format!("train-{}", creator.finalize().to_hex());
        if self.active.plans.iter().any(|plan| plan.uid == uid) {
            return Err("episode UID collision".into());
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.plans.push(Plan {
            uid: uid.clone(),
            generator_manifest_blake3: manifest_blake3,
            scenario_blake3,
            seed,
            generated_at_ns,
            assignments,
        });
        let epoch = self.publish(next)?;
        Ok((uid, epoch))
    }

    /// Append only completed, externally cross-checked root outcomes for a
    /// plan that existed before the run. A later run never mutates an old one.
    pub fn append_run(
        &mut self,
        uid: &str,
        trace_blake3: &str,
        episodes: Vec<Episode>,
    ) -> Result<String, String> {
        let plan = self.plan(uid).ok_or("unregistered episode")?;
        let completed_at_ns = now_ns()?;
        if self.active.runs.iter().any(|old| old.uid == uid)
            || completed_at_ns <= plan.generated_at_ns
            || !is_hash(trace_blake3)
            || episodes.len() != plan.assignments.len()
        {
            return Err("source run is not a fresh, complete registered plan".into());
        }
        let mut seen = BTreeSet::new();
        for episode in &episodes {
            if !seen.insert(&episode.task)
                || episode.answer.is_empty()
                || episode.answer.len() > 4096
                || !plan
                    .assignments
                    .iter()
                    .any(|a| a.task == episode.task && a.assignee == episode.agent)
            {
                return Err("source outcome differs from its registered assignment".into());
            }
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.runs.push(SourceRun {
            uid: uid.into(),
            trace_blake3: trace_blake3.into(),
            completed_at_ns,
            episodes,
        });
        self.publish(next)
    }

    /// Mint only explicit relations from completed prior tasks to later,
    /// different registered target assignments. Neither case-store content
    /// nor a requested target UID ever creates a grant on its own.
    pub fn authorize_target(&mut self, grants: Vec<Grant>) -> Result<String, String> {
        if grants.is_empty() {
            return Err("no explicit cross-target grants".into());
        }
        let mut seen = BTreeSet::new();
        for grant in &grants {
            let source = self
                .active
                .plans
                .iter()
                .find(|plan| plan.uid == grant.source_uid)
                .ok_or("unregistered source plan")?;
            let target = self
                .active
                .plans
                .iter()
                .find(|plan| plan.uid == grant.target_uid)
                .ok_or("unregistered target plan")?;
            let run = self
                .active
                .runs
                .iter()
                .find(|run| run.uid == grant.source_uid)
                .ok_or("source has not completed")?;
            let source_assignment = source
                .assignments
                .iter()
                .find(|a| a.task == grant.source_task)
                .ok_or("unassigned source")?;
            let target_assignment = target
                .assignments
                .iter()
                .find(|a| a.task == grant.target_task)
                .ok_or("unassigned target")?;
            if source.uid == target.uid
                || source.scenario_blake3 == target.scenario_blake3
                || source_assignment.task == target_assignment.task
                || source_assignment.question_blake3 == target_assignment.question_blake3
                || source_assignment.assignee != grant.principal
                || target_assignment.assignee != grant.principal
                || run.completed_at_ns >= target.generated_at_ns
                || !run
                    .episodes
                    .iter()
                    .any(|episode| episode.task == grant.source_task)
                || self
                    .active
                    .withdrawn
                    .iter()
                    .any(|id| id.uid == grant.source_uid && id.task == grant.source_task)
                || self.active.grants.iter().any(|old| {
                    old.principal == grant.principal
                        && old.target_uid == grant.target_uid
                        && old.target_task == grant.target_task
                })
                || !is_hash(&grant.capability_blake3)
                || grant.valid_until <= now_s()?
                || !seen.insert((&grant.target_uid, &grant.target_task))
            {
                return Err(
                    "grant is not a new disjoint and prior source-to-target assignment".into(),
                );
            }
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.grants.extend(grants);
        self.publish(next)
    }

    /// Remove every current grant for one principal and target assignment.
    pub fn revoke(
        &mut self,
        principal: &str,
        target_uid: &str,
        target_task: &str,
    ) -> Result<String, String> {
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        let before = next.grants.len();
        next.grants.retain(|grant| {
            grant.principal != principal
                || grant.target_uid != target_uid
                || grant.target_task != target_task
        });
        if before == next.grants.len() {
            return Err("no such current grant".into());
        }
        self.publish(next)
    }

    /// Withdraw one completed source task from every historical query.
    pub fn retract(&mut self, source_uid: &str, source_task: &str) -> Result<String, String> {
        let source = SourceId {
            uid: source_uid.into(),
            task: source_task.into(),
        };
        if !self.active.runs.iter().any(|run| {
            run.uid == source.uid
                && run
                    .episodes
                    .iter()
                    .any(|episode| episode.task == source.task)
        }) || self.active.withdrawn.contains(&source)
        {
            return Err("unknown or withdrawn source".into());
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.withdrawn.push(source);
        self.publish(next)
    }

    /// Bind a real later completed answer to the earlier *same question* and
    /// agent, then withdraw the stale content from all historical queries.
    /// The replacement must have been registered before its actual run.
    pub fn supersede(&mut self, prior: SourceId, replacement: SourceId) -> Result<String, String> {
        if prior == replacement || self.active.withdrawn.contains(&prior) {
            return Err("unknown or already withdrawn predecessor".into());
        }
        let old_plan = self.plan(&prior.uid).ok_or("unregistered predecessor")?;
        let new_plan = self
            .plan(&replacement.uid)
            .ok_or("unregistered replacement")?;
        let old_run = self
            .active
            .runs
            .iter()
            .find(|run| run.uid == prior.uid)
            .ok_or("uncompleted predecessor")?;
        let new_run = self
            .active
            .runs
            .iter()
            .find(|run| run.uid == replacement.uid)
            .ok_or("uncompleted replacement")?;
        let old_assignment = old_plan
            .assignments
            .iter()
            .find(|a| a.task == prior.task)
            .ok_or("unassigned predecessor")?;
        let new_assignment = new_plan
            .assignments
            .iter()
            .find(|a| a.task == replacement.task)
            .ok_or("unassigned replacement")?;
        let old_episode = old_run
            .episodes
            .iter()
            .find(|a| a.task == prior.task)
            .ok_or("unobserved predecessor")?;
        let new_episode = new_run
            .episodes
            .iter()
            .find(|a| a.task == replacement.task)
            .ok_or("unobserved replacement")?;
        if new_run.completed_at_ns <= old_run.completed_at_ns
            || new_plan.generated_at_ns <= old_run.completed_at_ns
            || old_assignment.question_blake3 != new_assignment.question_blake3
            || old_assignment.assignee != new_assignment.assignee
            || old_episode.answer == new_episode.answer
                && old_episode.correct == new_episode.correct
        {
            return Err("no later observed same-question correction".into());
        }
        let mut next = self.active.clone();
        next.parent = Some(self.active_id.clone());
        next.withdrawn.push(prior.clone());
        next.successors.push((prior, replacement));
        self.publish(next)
    }

    /// Query a prior source only when a fresh current grant and the requested
    /// immutable historical epoch both contain that exact target relation.
    pub fn query(
        &mut self,
        principal: &str,
        target: (&str, &str),
        source: (&str, &str),
        epoch_id: &str,
        capability: &[u8],
    ) -> Result<(Episode, String), String> {
        let (target_uid, target_task) = target;
        let (source_uid, source_task) = source;
        if capability.len() != 32 {
            return Err("unavailable".into());
        }
        let current_id = Self::read_active(&self.root).map_err(|_| "unavailable")?;
        self.active = Self::read_epoch(&self.root, &current_id).map_err(|_| "unavailable")?;
        self.active_id = current_id;
        let grant = self
            .active
            .grants
            .iter()
            .find(|grant| {
                grant.principal == principal
                    && grant.target_uid == target_uid
                    && grant.target_task == target_task
                    && grant.source_uid == source_uid
                    && grant.source_task == source_task
                    && grant.capability_blake3 == hash(capability)
                    && now_s().is_ok_and(|time| time < grant.valid_until)
            })
            .ok_or("unavailable")?;
        let past = Self::read_epoch(&self.root, epoch_id).map_err(|_| "unavailable")?;
        if !past.grants.contains(grant)
            || self
                .active
                .withdrawn
                .iter()
                .any(|id| id.uid == source_uid && id.task == source_task)
        {
            return Err("unavailable".into());
        }
        let source_plan = past
            .plans
            .iter()
            .find(|plan| plan.uid == source_uid)
            .ok_or("unavailable")?;
        let target_plan = past
            .plans
            .iter()
            .find(|plan| plan.uid == target_uid)
            .ok_or("unavailable")?;
        let source_run = past
            .runs
            .iter()
            .find(|run| run.uid == source_uid)
            .ok_or("unavailable")?;
        let source = source_plan
            .assignments
            .iter()
            .find(|a| a.task == source_task)
            .ok_or("unavailable")?;
        let target = target_plan
            .assignments
            .iter()
            .find(|a| a.task == target_task)
            .ok_or("unavailable")?;
        if source_uid == target_uid
            || source_task == target_task
            || source_plan.scenario_blake3 == target_plan.scenario_blake3
            || source.question_blake3 == target.question_blake3
            || source.assignee != principal
            || target.assignee != principal
            || source_run.completed_at_ns >= target_plan.generated_at_ns
        {
            return Err("unavailable".into());
        }
        let episode = source_run
            .episodes
            .iter()
            .find(|episode| episode.task == source_task && episode.agent == principal)
            .ok_or("unavailable")?
            .clone();
        let scope = DomainText::parse("source.task", format!("{source_uid}:{source_task}"))
            .map_err(|_| "unavailable")?;
        let epoch = EpochIdentity::from_content(identity(&epoch_bytes(&past)?));
        let principal_identity = identity(principal.as_bytes());
        let policy = Policy {
            identity: identity(b"neural-stream.disjoint-case-policy.v2"),
            ordering_identity: identity(b"neural-stream.disjoint-case-order.v2"),
            max_families: 1,
            max_statuses: 1,
            max_fields: 5,
            max_authority_scopes: 1,
            max_page_items: 1,
            max_total_items: 1,
            max_scan_items: 1,
        };
        let authority = AuthorityFacts {
            decision_identity: identity(&epoch_bytes(&self.active)?),
            principal_identity,
            can_read: true,
            allowed_scopes: vec![scope.clone()],
            sensitivity_ceiling: Sensitivity::Internal,
            allowed_fields: FIELDS.to_vec(),
            observed_at: now_s()?,
            valid_until: grant.valid_until,
        };
        let filters = Filters {
            identity: identity(
                format!("{target_uid}:{target_task}:{source_uid}:{source_task}:active").as_bytes(),
            ),
            families: vec![ArtifactFamily::Episode],
            scope,
            valid_time: ValidTime {
                from: None,
                until: None,
            },
            statuses: vec![ArtifactStatus::Active],
            sensitivity_ceiling: Sensitivity::Internal,
            fields: FIELDS.to_vec(),
        };
        let request = query::Request {
            repository_identity: identity(
                b"neural-stream.creator-owned-disjoint-case-repository.v2",
            ),
            epoch,
            principal_identity,
            authority,
            filters,
            bounds: Bounds {
                page_items: 1,
                total_items: 1,
            },
            policy_identity: policy.identity,
            continuation: None,
            current_time: Some(now_s()?),
        };
        let mut host = CasePort {
            repository: self,
            epoch_id: epoch_id.into(),
            principal: principal.into(),
            source_uid: source_uid.into(),
            source_task: source_task.into(),
            episode: episode.clone(),
        };
        let response = crate::query::execute(
            &mut host,
            request,
            policy,
            crate::query::Source::Authoritative,
        )
        .map_err(|_| "unavailable")?;
        if !response.page.complete || response.page.records.len() != 1 || response.receipt.truncated
        {
            return Err("unavailable".into());
        }
        Ok((episode, response.receipt.receipt_blake3))
    }
}

struct CasePort<'a> {
    repository: &'a mut Repository,
    epoch_id: String,
    principal: String,
    source_uid: String,
    source_task: String,
    episode: Episode,
}

impl RepositoryPort for CasePort<'_> {
    fn authoritative_scan(
        &mut self,
        plan: &query::Plan,
    ) -> Result<ScanObservation, OperationFailure> {
        if hex(plan.epoch.content_identity()) != self.epoch_id
            || hex(plan.principal_identity) != hex(identity(self.principal.as_bytes()))
            || plan.filters.scope.as_str() != format!("{}:{}", self.source_uid, self.source_task)
            || self.episode.task != self.source_task
            || self.episode.agent != self.principal
        {
            return Err(OperationFailure::RepositoryAdapter);
        }
        let bytes =
            serde_json::to_vec(&self.episode).map_err(|_| OperationFailure::RepositoryAdapter)?;
        let record = query::Record {
            artifact_id: ArtifactId::parse(format!(
                "source:{}:{}",
                self.source_uid, self.source_task
            ))
            .map_err(|_| OperationFailure::RepositoryAdapter)?,
            content_identity: identity(&bytes),
            family: ArtifactFamily::Episode,
            scope: plan.filters.scope.clone(),
            valid_time: ValidTime {
                from: None,
                until: None,
            },
            status: ArtifactStatus::Active,
            sensitivity: Sensitivity::Internal,
            available_fields: FIELDS.to_vec(),
        };
        Ok(ScanObservation {
            binding: query::Binding::from_plan(plan),
            records: vec![record],
            adapter_identity: identity(b"neural-stream.disjoint-case-authoritative-scan.v2"),
            complete: true,
        })
    }
    fn accelerated_scan(
        &mut self,
        _: &query::Plan,
        _: query::Kind,
    ) -> Result<Option<ScanObservation>, OperationFailure> {
        Ok(None)
    }
}

impl ReceiptPort for CasePort<'_> {
    fn record(&mut self, receipt: &Receipt) -> Result<(), OperationFailure> {
        if receipt.epoch_blake3 != self.epoch_id
            || receipt.principal_blake3 != hex(identity(self.principal.as_bytes()))
            || !receipt.complete
            || receipt.truncated
            || receipt.result_items != 1
        {
            return Err(OperationFailure::Receipt);
        }
        let bytes = serde_json::to_vec(receipt).map_err(|_| OperationFailure::Receipt)?;
        let id = self.repository.next_receipt;
        // An ID is consumed once a receipt is installed under it, so the last ID
        // is refused here: nothing could follow it, and the next receipt would
        // replace the one installed there.
        let next = id.checked_add(1).ok_or(OperationFailure::Receipt)?;
        let receipts = self.repository.root.join("receipts");
        let path = receipts.join(format!("{id:016x}.json"));
        // Stage outside `receipts/`, whose entries `open` parses by name, and
        // rename in. A write interrupted after the file is created would
        // otherwise leave a partial receipt at this id, and the id is only
        // consumed by an installed receipt, so every later query in this process
        // would fail.
        let staged = self.repository.root.join(format!(
            "receipt.next.{}",
            hash(&capability().map_err(|_| OperationFailure::Receipt)?)
        ));
        if immutable(&staged, &bytes).is_err() {
            let _ = fs::remove_file(&staged);
            return Err(OperationFailure::Receipt);
        }
        if fs::rename(&staged, &path).is_err() {
            let _ = fs::remove_file(&staged);
            return Err(OperationFailure::Receipt);
        }
        // The receipt is installed under `id` whatever happens next, so the ID
        // is consumed before the directory sync, which can still fail.
        self.repository.next_receipt = next;
        File::open(&receipts)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| OperationFailure::Receipt)
    }
}

/// Draw an issuer-owned 256-bit capability from the OS CSPRNG.
pub fn capability() -> Result<[u8; 32], String> {
    let mut bytes = [0; 32];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "neural-disjoint-repo-{}-{}",
            std::process::id(),
            hash(&capability().unwrap())
        ))
    }

    fn plan(uid: &str, task: &str, question: &str, created: u128) -> Plan {
        Plan {
            uid: uid.into(),
            generator_manifest_blake3: hash(b"issuer-authenticated synthetic TRAIN generator"),
            scenario_blake3: hash(uid.as_bytes()),
            seed: 7,
            generated_at_ns: created,
            assignments: vec![Assignment {
                task: task.into(),
                assignee: "a0".into(),
                question_blake3: hash(question.as_bytes()),
            }],
        }
    }

    fn run(uid: &str, task: &str, answer: &str, completed: u128) -> SourceRun {
        SourceRun {
            uid: uid.into(),
            trace_blake3: hash(answer.as_bytes()),
            completed_at_ns: completed,
            episodes: vec![Episode {
                task: task.into(),
                agent: "a0".into(),
                answer: answer.into(),
                correct: true,
            }],
        }
    }

    fn grant(
        source_uid: &str,
        source_task: &str,
        target_uid: &str,
        target_task: &str,
        secret: &[u8; 32],
    ) -> Grant {
        Grant {
            principal: "a0".into(),
            source_uid: source_uid.into(),
            source_task: source_task.into(),
            target_uid: target_uid.into(),
            target_task: target_task.into(),
            capability_blake3: hash(secret),
            valid_until: i64::MAX,
        }
    }

    #[test]
    fn interrupted_pointer_publication_and_receipt_hole_reopen_without_id_reuse() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let stale = root.join("active.next.interrupted");
        immutable(&stale, b"inert abandoned candidate").unwrap();
        let mut next = repo.active.clone();
        next.parent = Some(repo.active_id.clone());
        next.plans.push(plan("old", "t1", "Osprey", 1));
        let published = repo.publish(next).unwrap();
        assert_eq!(fs::read(stale).unwrap(), b"inert abandoned candidate");
        immutable(&root.join("receipts/0000000000000000.json"), b"old").unwrap();
        immutable(&root.join("receipts/0000000000000002.json"), b"another old").unwrap();
        let reopened = Repository::open(&root).unwrap();
        assert_eq!(reopened.active_id(), published);
        assert_eq!(reopened.plan("old").unwrap().uid, "old");
        assert_eq!(reopened.next_receipt, 3);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn slow_and_oversized_creator_generators_have_hard_wall_and_memory_limits() {
        let root = root();
        private_dir(&root).unwrap();
        let slow = root.join("slow-generator");
        fs::write(&slow, b"#!/bin/sh\nwhile :; do :; done\n").unwrap();
        fs::set_permissions(&slow, fs::Permissions::from_mode(0o500)).unwrap();
        let started = Instant::now();
        assert_eq!(
            bounded_generator_output(&slow, 17, Duration::from_millis(150)).unwrap_err(),
            "generator deadline exceeded"
        );
        assert!(started.elapsed() < Duration::from_secs(2));

        let flood = root.join("flood-generator");
        fs::write(&flood, b"#!/bin/sh\nwhile :; do printf '%01024d' 0; done\n").unwrap();
        fs::set_permissions(&flood, fs::Permissions::from_mode(0o500)).unwrap();
        let started = Instant::now();
        assert_eq!(
            bounded_generator_output(&flood, 17, Duration::from_secs(3)).unwrap_err(),
            "generator stdout exceeded 1 MiB"
        );
        assert!(started.elapsed() < Duration::from_secs(2));

        let stderr_flood = root.join("stderr-generator");
        fs::write(
            &stderr_flood,
            b"#!/bin/sh\nwhile :; do printf '%01024d' 0 >&2; done\n",
        )
        .unwrap();
        fs::set_permissions(&stderr_flood, fs::Permissions::from_mode(0o500)).unwrap();
        let started = Instant::now();
        assert_eq!(
            bounded_generator_output(&stderr_flood, 17, Duration::from_millis(150)).unwrap_err(),
            "generator deadline exceeded"
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        fs::remove_dir_all(root).unwrap();
    }

    /// A reviewed generator may print the full 1 MiB. The reader must take it
    /// as fast as the pipe delivers: 128 reads of 8 KiB, each followed by a
    /// sleep of at least 5 ms, spend at least 640 ms before end of file and
    /// miss a 600 ms deadline on every try. A loaded host may delay a fast
    /// reader past 600 ms once, so any of five tries may deliver the bytes.
    /// Refusing one byte more is about size, not speed: it gets the service
    /// deadline.
    #[test]
    fn maximal_generator_output_is_read_as_fast_as_the_pipe_delivers() {
        let root = root();
        private_dir(&root).unwrap();
        let maximal = root.join("maximal-generator");
        fs::write(&maximal, b"#!/bin/sh\nprintf '%01048576d' 0\n").unwrap();
        fs::set_permissions(&maximal, fs::Permissions::from_mode(0o500)).unwrap();
        let expected = Ok(vec![b'0'; MAX_EPOCH_BYTES]);
        let misses: Vec<_> = (0..5)
            .map(|_| bounded_generator_output(&maximal, 17, Duration::from_millis(600)))
            .take_while(|output| *output != expected)
            .map(|output| output.map(|bytes| bytes.len()))
            .collect();
        assert!(misses.len() < 5, "{misses:?}");

        let over = root.join("over-generator");
        fs::write(&over, b"#!/bin/sh\nprintf '%01048577d' 0\n").unwrap();
        fs::set_permissions(&over, fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(
            bounded_generator_output(&over, 17, GENERATOR_DEADLINE),
            Err("generator stdout exceeded 1 MiB".to_string())
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// Waiting for a generator that prints nothing blocks in the kernel until
    /// the deadline instead of polling the pipe in a loop: the reading thread
    /// spends a small fraction of the deadline on the CPU.
    #[test]
    fn silent_generator_is_awaited_without_spinning() {
        fn thread_cpu() -> Duration {
            let schedstat = fs::read_to_string("/proc/thread-self/schedstat").unwrap();
            Duration::from_nanos(
                schedstat
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .parse()
                    .unwrap(),
            )
        }
        let root = root();
        private_dir(&root).unwrap();
        let silent = root.join("silent-generator");
        fs::write(&silent, b"#!/bin/sh\nwhile :; do :; done\n").unwrap();
        fs::set_permissions(&silent, fs::Permissions::from_mode(0o500)).unwrap();
        let cpu = thread_cpu();
        let started = Instant::now();
        assert_eq!(
            bounded_generator_output(&silent, 17, Duration::from_millis(400)),
            Err("generator deadline exceeded".to_string())
        );
        let (elapsed, cpu) = (started.elapsed(), thread_cpu() - cpu);
        assert!(elapsed >= Duration::from_millis(400), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
        assert!(
            cpu < Duration::from_millis(100),
            "{cpu:?} on the CPU in {elapsed:?}"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn issuer_pinned_output_bomb_cannot_publish_a_source_plan() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let flood = root.join("pinned-flood-generator");
        fs::write(&flood, b"#!/bin/sh\nwhile :; do printf '%01024d' 0; done\n").unwrap();
        fs::set_permissions(&flood, fs::Permissions::from_mode(0o500)).unwrap();
        let source = root.join("source.rs");
        fs::write(&source, "fn creator_generated_scenario() {}").unwrap();
        let manifest_epoch = repo.register_generator(&flood, &source, 17, 17).unwrap();
        let scenario = serde_json::to_string(&serde_json::json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": 17,
            "tasks": []
        }))
        .unwrap();
        assert_eq!(
            repo.register_plan(&scenario, "").unwrap_err(),
            "generator stdout exceeded 1 MiB"
        );
        assert_eq!(Repository::open(&root).unwrap().active_id(), manifest_epoch);
        fs::remove_dir_all(root).unwrap();
    }

    /// A receipt file interrupted mid-write leaves a partial file at the next
    /// id. The next query must replace it instead of failing on every retry.
    #[test]
    fn interrupted_receipt_write_does_not_wedge_queries() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let mut initial = repo.active.clone();
        initial.parent = Some(repo.active_id.clone());
        initial.plans = vec![
            plan("old", "t1", "Osprey", 10),
            plan("target", "later1-t1", "Plover", 30),
        ];
        initial.runs = vec![run("old", "t1", "observed old", 20)];
        repo.publish(initial).unwrap();
        let cap = capability().unwrap();
        repo.authorize_target(vec![grant("old", "t1", "target", "later1-t1", &cap)])
            .unwrap();
        let epoch = repo.active_id().to_owned();
        let partial = root.join("receipts/0000000000000000.json");
        fs::write(&partial, b"{\"schema\":").unwrap();
        fs::write(root.join("receipt.next.deadbeef"), b"inert").unwrap();

        let (episode, receipt) = repo
            .query("a0", ("target", "later1-t1"), ("old", "t1"), &epoch, &cap)
            .unwrap();
        assert_eq!(episode.answer, "observed old");
        let stored: serde_json::Value =
            serde_json::from_slice(&fs::read(&partial).unwrap()).unwrap();
        assert_eq!(stored["receipt_blake3"].as_str(), Some(receipt.as_str()));
        assert_eq!(repo.next_receipt, 1);
        assert_eq!(Repository::open(&root).unwrap().next_receipt, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fresh_receipt_requires_historical_and_current_disjoint_grant() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let mut initial = repo.active.clone();
        initial.parent = Some(repo.active_id.clone());
        initial.plans = vec![
            plan("old", "t1", "Osprey", 10),
            plan("target", "later1-t1", "Plover", 30),
            plan("heldout", "test-t1", "Osprey", 30),
        ];
        initial.runs = vec![run("old", "t1", "observed old", 20)];
        repo.publish(initial).unwrap();
        let cap = capability().unwrap();
        assert!(
            repo.authorize_target(vec![grant("old", "t1", "old", "t1", &cap)])
                .is_err()
        );
        assert!(
            repo.authorize_target(vec![grant("old", "t1", "heldout", "test-t1", &cap)])
                .is_err()
        );
        assert!(
            repo.authorize_target(vec![grant("old", "t1", "target", "later1-t1", &cap)])
                .is_ok()
        );
        let epoch = repo.active_id().to_owned();
        let (episode, receipt) = repo
            .query("a0", ("target", "later1-t1"), ("old", "t1"), &epoch, &cap)
            .unwrap();
        assert_eq!(episode.answer, "observed old");
        assert!(is_hash(&receipt));
        assert!(
            repo.query("a1", ("target", "later1-t1"), ("old", "t1"), &epoch, &cap)
                .is_err()
        );
        assert!(
            repo.query("a0", ("test-uid", "later1-t1"), ("old", "t1"), &epoch, &cap)
                .is_err()
        );
        assert!(
            repo.query(
                "a0",
                ("target", "later1-t1"),
                ("legacy-case-store", "t1"),
                &epoch,
                &cap
            )
            .is_err()
        );
        let before_grant = repo.active.parent.clone().unwrap();
        assert!(
            repo.query(
                "a0",
                ("target", "later1-t1"),
                ("old", "t1"),
                &before_grant,
                &cap
            )
            .is_err()
        );

        let mut corrected = repo.active.clone();
        corrected.parent = Some(repo.active_id.clone());
        corrected
            .plans
            .push(plan("new", "correction-t1", "Osprey", 40));
        corrected
            .runs
            .push(run("new", "correction-t1", "observed correction", 50));
        corrected.plans.push(plan("next", "later2-t1", "Heron", 60));
        repo.publish(corrected).unwrap();
        assert!(
            repo.authorize_target(vec![grant(
                "new",
                "correction-t1",
                "target",
                "later1-t1",
                &cap
            )])
            .is_err()
        );
        repo.supersede(
            SourceId {
                uid: "old".into(),
                task: "t1".into(),
            },
            SourceId {
                uid: "new".into(),
                task: "correction-t1".into(),
            },
        )
        .unwrap();
        assert!(
            repo.query("a0", ("target", "later1-t1"), ("old", "t1"), &epoch, &cap)
                .is_err()
        );
        assert!(
            repo.authorize_target(vec![grant("old", "t1", "next", "later2-t1", &cap)])
                .is_err()
        );
        let new_cap = capability().unwrap();
        repo.authorize_target(vec![grant(
            "new",
            "correction-t1",
            "next",
            "later2-t1",
            &new_cap,
        )])
        .unwrap();
        let current = repo.active_id().to_owned();
        assert_eq!(
            repo.query(
                "a0",
                ("next", "later2-t1"),
                ("new", "correction-t1"),
                &current,
                &new_cap
            )
            .unwrap()
            .0
            .answer,
            "observed correction"
        );
        repo.revoke("a0", "next", "later2-t1").unwrap();
        assert!(
            Repository::open(&root)
                .unwrap()
                .query(
                    "a0",
                    ("next", "later2-t1"),
                    ("new", "correction-t1"),
                    &current,
                    &new_cap
                )
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// Supersession needs a replacement registered after the predecessor's run and
    /// observed after it, for the same question and assignee, with a changed outcome.
    #[test]
    fn supersession_requires_a_later_same_question_correction() {
        let attempt = |configure: &dyn Fn(&mut Plan, &mut SourceRun)| {
            let root = root();
            let mut repo = Repository::new(&root).unwrap();
            let mut next = repo.active.clone();
            next.parent = Some(repo.active_id.clone());
            let mut replacement_plan = plan("new", "correction-t1", "Osprey", 40);
            let mut replacement_run = run("new", "correction-t1", "observed correction", 50);
            configure(&mut replacement_plan, &mut replacement_run);
            next.plans = vec![plan("old", "t1", "Osprey", 10), replacement_plan];
            next.runs = vec![run("old", "t1", "observed old", 20), replacement_run];
            repo.publish(next).unwrap();
            let result = repo.supersede(
                SourceId {
                    uid: "old".into(),
                    task: "t1".into(),
                },
                SourceId {
                    uid: "new".into(),
                    task: "correction-t1".into(),
                },
            );
            fs::remove_dir_all(root).unwrap();
            result.map(|_| ())
        };
        let refused = Err("no later observed same-question correction".to_owned());

        assert_eq!(attempt(&|_, _| {}), Ok(()));
        // The replacement is registered strictly after the predecessor's run.
        for created in [15, 20] {
            assert_eq!(attempt(&|plan, _| plan.generated_at_ns = created), refused);
        }
        assert_eq!(attempt(&|plan, _| plan.generated_at_ns = 21), Ok(()));
        // Its run completes strictly after the predecessor's run.
        for completed in [15, 20] {
            assert_eq!(
                attempt(&|plan, run| {
                    plan.generated_at_ns = 21;
                    run.completed_at_ns = completed;
                }),
                refused
            );
        }
        // The question and the assignee are the predecessor's.
        assert_eq!(
            attempt(&|plan, _| plan.assignments[0].question_blake3 = hash(b"Plover")),
            refused
        );
        assert_eq!(
            attempt(&|plan, run| {
                plan.assignments[0].assignee = "a1".into();
                run.episodes[0].agent = "a1".into();
            }),
            refused
        );
        // The outcome changes: a repeated answer and correctness is no correction,
        // while a changed correctness alone is one.
        assert_eq!(
            attempt(&|_, run| run.episodes[0].answer = "observed old".into()),
            refused
        );
        assert_eq!(
            attempt(&|_, run| {
                run.episodes[0].answer = "observed old".into();
                run.episodes[0].correct = false;
            }),
            Ok(())
        );
    }

    /// A query re-checks the stored relation it serves: a published grant whose
    /// source and target are not a disjoint, prior, same-principal pair is refused.
    #[test]
    fn query_refuses_a_stored_grant_that_is_not_a_disjoint_prior_relation() {
        let attempt = |configure: &dyn Fn(&mut Plan, &mut Plan, &mut SourceRun)| {
            let root = root();
            let mut repo = Repository::new(&root).unwrap();
            let cap = capability().unwrap();
            let mut source_plan = plan("old", "t1", "Osprey", 10);
            let mut target_plan = plan("target", "later1-t1", "Plover", 30);
            let mut source_run = run("old", "t1", "observed old", 20);
            configure(&mut source_plan, &mut target_plan, &mut source_run);
            let target_task = target_plan.assignments[0].task.clone();
            let mut next = repo.active.clone();
            next.parent = Some(repo.active_id.clone());
            next.plans = vec![source_plan, target_plan];
            next.runs = vec![source_run];
            next.grants = vec![grant("old", "t1", "target", &target_task, &cap)];
            repo.publish(next).unwrap();
            let epoch = repo.active_id().to_owned();
            let result = repo
                .query("a0", ("target", &target_task), ("old", "t1"), &epoch, &cap)
                .map(|(episode, _)| episode.answer);
            fs::remove_dir_all(root).unwrap();
            result
        };
        let unavailable = Err("unavailable".to_owned());

        assert_eq!(attempt(&|_, _, _| {}), Ok("observed old".to_owned()));
        assert_eq!(
            attempt(&|_, target, _| target.assignments[0].task = "t1".into()),
            unavailable
        );
        assert_eq!(
            attempt(&|source, target, _| target.scenario_blake3 = source.scenario_blake3.clone()),
            unavailable
        );
        assert_eq!(
            attempt(&|_, target, _| target.assignments[0].question_blake3 = hash(b"Osprey")),
            unavailable
        );
        assert_eq!(
            attempt(&|source, _, _| source.assignments[0].assignee = "a1".into()),
            unavailable
        );
        assert_eq!(
            attempt(&|_, target, _| target.assignments[0].assignee = "a1".into()),
            unavailable
        );
        // The source run completes strictly before the target was registered.
        for completed in [30, 35] {
            assert_eq!(
                attempt(&|_, _, run| run.completed_at_ns = completed),
                unavailable
            );
        }
        assert_eq!(
            attempt(&|_, _, run| run.completed_at_ns = 29),
            Ok("observed old".to_owned())
        );
    }

    #[test]
    fn withdrawing_one_completed_source_does_not_hide_unrelated_agent() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let mut source = plan("source", "t1", "Osprey", 10);
        source.assignments.push(Assignment {
            task: "t2".into(),
            assignee: "a1".into(),
            question_blake3: hash(b"source launch window"),
        });
        let mut target = plan("target", "later-t1", "Plover", 30);
        target.assignments.push(Assignment {
            task: "later-t2".into(),
            assignee: "a1".into(),
            question_blake3: hash(b"target launch window"),
        });
        let mut completed = run("source", "t1", "source answer one", 20);
        completed.episodes.push(Episode {
            task: "t2".into(),
            agent: "a1".into(),
            answer: "source answer two".into(),
            correct: true,
        });
        let mut initial = repo.active.clone();
        initial.parent = Some(repo.active_id.clone());
        initial.plans = vec![source, target];
        initial.runs = vec![completed];
        repo.publish(initial).unwrap();
        let first_cap = capability().unwrap();
        let second_cap = capability().unwrap();
        let mut second = grant("source", "t2", "target", "later-t2", &second_cap);
        second.principal = "a1".into();
        repo.authorize_target(vec![
            grant("source", "t1", "target", "later-t1", &first_cap),
            second,
        ])
        .unwrap();
        let epoch = repo.active_id().to_owned();
        assert!(
            repo.query(
                "a0",
                ("target", "later-t1"),
                ("source", "t1"),
                &epoch,
                &first_cap
            )
            .is_ok()
        );
        assert!(
            repo.query(
                "a1",
                ("target", "later-t2"),
                ("source", "t2"),
                &epoch,
                &second_cap
            )
            .is_ok()
        );
        repo.retract("source", "t1").unwrap();
        assert!(
            repo.query(
                "a0",
                ("target", "later-t1"),
                ("source", "t1"),
                &epoch,
                &first_cap
            )
            .is_err()
        );
        assert_eq!(
            repo.query(
                "a1",
                ("target", "later-t2"),
                ("source", "t2"),
                &epoch,
                &second_cap
            )
            .unwrap()
            .0
            .answer,
            "source answer two"
        );
        repo.revoke("a1", "target", "later-t2").unwrap();
        assert!(
            Repository::open(&root)
                .unwrap()
                .query(
                    "a1",
                    ("target", "later-t2"),
                    ("source", "t2"),
                    &epoch,
                    &second_cap
                )
                .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// A generator artifact interrupted mid-copy leaves a partial file at the
    /// install path. Registration must recover by replacing it with the exact
    /// bytes the manifest binds, not wedge on `create_new`.
    #[test]
    fn interrupted_generator_install_does_not_wedge_registration() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let artifact = root.join("generator-source.bin");
        fs::write(&artifact, b"#!/bin/sh\nexit 0\n").unwrap();
        let source = root.join("source.rs");
        fs::write(&source, "fn creator_generated_scenario() {}\n").unwrap();
        let digest = hash(&fs::read(&artifact).unwrap());
        let installed = root.join(format!("generator.{digest}.bin"));
        fs::write(&installed, b"partial").unwrap();

        let published = repo.register_generator(&artifact, &source, 1, 2).unwrap();
        assert_eq!(
            fs::read(&installed).unwrap(),
            fs::read(&artifact).unwrap(),
            "install path must hold the bound artifact bytes"
        );
        assert_eq!(Repository::open(&root).unwrap().active_id(), published);
        fs::remove_dir_all(root).unwrap();
    }
    /// An epoch file interrupted mid-write leaves partial bytes under the name
    /// of the bytes the writer holds. Publishing must restore it, because the
    /// name is the hash of those bytes and no pointer can reference it yet.
    /// `open` parses every entry of `receipts/` by name, which is why receipt
    /// staging happens in the repository root instead.
    #[test]
    fn nonconforming_receipt_entry_is_refused_at_open() {
        let root = root();
        Repository::new(&root).unwrap();
        fs::write(root.join("receipts/receipt.next.deadbeef"), b"inert").unwrap();
        assert_eq!(
            Repository::open(&root).err(),
            Some("invalid receipt ID".to_owned())
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_epoch_write_does_not_wedge_publication() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let mut next = repo.active.clone();
        next.parent = Some(repo.active_id.clone());
        next.plans.push(plan("partial", "t1", "Osprey", 1));
        let bytes = epoch_bytes(&next).unwrap();
        let id = hash(&bytes);
        fs::write(root.join("epochs").join(&id), &bytes[..7]).unwrap();

        let published = repo.publish(next).unwrap();
        assert_eq!(published, id);
        assert_eq!(fs::read(root.join("epochs").join(&id)).unwrap(), bytes);
        assert_eq!(Repository::open(&root).unwrap().active_id(), published);
        fs::remove_dir_all(root).unwrap();
    }

    /// Run `operation` on its own thread and return its result, or an error when
    /// it is still running after five seconds because it waits for a writer on
    /// `fifo`; the FIFO is then opened for writing until the thread ends.
    fn without_waiting<T: Send + 'static>(
        fifo: &Path,
        operation: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, String> {
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let _ = sender.send(operation());
        });
        let outcome = match receiver.recv_timeout(Duration::from_secs(5)) {
            Ok(value) => Ok(value),
            Err(_) => {
                loop {
                    drop(rustix::fs::open(
                        fifo,
                        rustix::fs::OFlags::WRONLY
                            | rustix::fs::OFlags::NONBLOCK
                            | rustix::fs::OFlags::CLOEXEC,
                        rustix::fs::Mode::empty(),
                    ));
                    match receiver.recv_timeout(Duration::from_millis(100)) {
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        _ => break,
                    }
                }
                Err("waited for a writer on a FIFO".to_owned())
            }
        };
        worker.join().unwrap();
        outcome
    }

    /// Anything but a regular file under an epoch's name is an orphan that
    /// publication replaces: a FIFO without waiting for a writer, and a symlink
    /// rather than following it, even to a copy of the same bytes.
    #[test]
    fn publish_replaces_anything_but_a_regular_file_under_the_epoch_name() {
        for symlinked in [false, true] {
            let root = root();
            let mut repository = Repository::new(&root).unwrap();
            let mut next = repository.active.clone();
            next.parent = Some(repository.active_id.clone());
            next.plans.push(plan("orphan", "t1", "Osprey", 1));
            let bytes = epoch_bytes(&next).unwrap();
            let target = root.join("epochs").join(hash(&bytes));
            if symlinked {
                let elsewhere = root.join("elsewhere");
                fs::write(&elsewhere, &bytes).unwrap();
                std::os::unix::fs::symlink(&elsewhere, &target).unwrap();
            } else {
                rustix::fs::mkfifoat(
                    rustix::fs::CWD,
                    &target,
                    rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
                )
                .unwrap();
            }

            let published = without_waiting(&target, move || repository.publish(next));
            assert_eq!(published, Ok(Ok(hash(&bytes))), "symlinked {symlinked}");
            assert!(fs::symlink_metadata(&target).unwrap().is_file());
            assert_eq!(fs::read(&target).unwrap(), bytes);
            fs::remove_dir_all(root).unwrap();
        }
    }

    /// A persisted read stops one byte past its limit even when the descriptor
    /// reports fewer bytes than the file holds, as procfs files report none:
    /// `/proc/self/stat` holds a few hundred bytes, and `/proc/self/pagemap`
    /// eight for every page of the address space, so only that bound keeps a
    /// read of it from filling memory. The pagemap read runs in a child process
    /// whose address space is limited to 1 GiB, which an unbounded read exhausts.
    #[test]
    fn persisted_reads_stop_one_byte_past_the_limit() {
        const CHILD: &str = "CASE_SERVICE_ADDRESS_SPACE_CHILD";
        if std::env::var_os(CHILD).is_some() {
            use rustix::process::{Resource, Rlimit};

            let maximum = rustix::process::getrlimit(Resource::As).maximum;
            rustix::process::setrlimit(
                Resource::As,
                Rlimit {
                    current: Some(maximum.map_or(1 << 30, |maximum| maximum.min(1 << 30))),
                    maximum,
                },
            )
            .unwrap();
            let pagemap = Path::new("/proc/self/pagemap");
            assert_eq!(fs::metadata(pagemap).unwrap().len(), 0);
            assert_eq!(
                read_persisted(pagemap, 15, "over the limit"),
                Err("over the limit".to_owned())
            );
            return;
        }

        let stat = Path::new("/proc/self/stat");
        assert_eq!(fs::metadata(stat).unwrap().len(), 0);
        assert_eq!(
            read_persisted(stat, 8, "over the limit"),
            Err("over the limit".to_owned())
        );
        assert!(read_persisted(stat, 4096, "over the limit").is_ok_and(|bytes| bytes.len() > 8));
        run_test_child(
            "repository::tests::persisted_reads_stop_one_byte_past_the_limit",
            CHILD,
            false,
        );
    }

    /// Serialized epochs exactly at the byte ceiling are accepted.
    #[test]
    fn epoch_serialization_accepts_exact_byte_limit() {
        let mut epoch = Epoch {
            schema: FORMAT.into(),
            parent: None,
            generator: None,
            plans: vec![Plan {
                uid: String::new(),
                generator_manifest_blake3: String::new(),
                scenario_blake3: String::new(),
                seed: 0,
                generated_at_ns: 0,
                assignments: Vec::new(),
            }],
            runs: Vec::new(),
            grants: Vec::new(),
            withdrawn: Vec::new(),
            successors: Vec::new(),
        };
        let base_len = epoch_bytes(&epoch).unwrap().len();
        epoch.plans[0].uid = "x".repeat(MAX_EPOCH_BYTES - base_len);
        let bytes = epoch_bytes(&epoch).expect("exact epoch byte limit must be accepted");
        assert_eq!(bytes.len(), MAX_EPOCH_BYTES);
    }

    /// Every public epoch mutation persists its exact predecessor, and correction links survive reopen.
    #[test]
    fn published_operations_persist_parent_and_supersession_links() {
        let root = root();
        let mut repo = Repository::new(&root).unwrap();
        let assert_parent = |repository: &Repository, parent: &str| {
            let reopened = Repository::open(&root).expect("published repository must reopen");
            assert_eq!(reopened.active_id(), repository.active_id());
            assert_eq!(reopened.active.parent.as_deref(), Some(parent));
        };
        let mut parent = repo.active_id().to_owned();

        let generator = root.join("generator.sh");
        fs::write(
            &generator,
            b"#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q%s-1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q%s-2\"}]}' \"$6\" \"$6\" \"$6\"\n",
        )
        .unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
        let source = root.join("source.rs");
        fs::write(&source, b"source bytes").unwrap();
        repo.register_generator(&generator, &source, 7, 9).unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        let scenario = |seed: u64, prefix: &str| {
            serde_json::json!({
                "format": "rwkv-clm-swarm-scenario",
                "name": "cooperative-2",
                "seed": seed,
                "agents": ["a0", "a1"],
                "tasks": [
                    {"id": format!("{prefix}t1"), "assignee": "a0", "question": format!("q{seed}-1")},
                    {"id": format!("{prefix}t2"), "assignee": "a1", "question": format!("q{seed}-2")}
                ]
            })
            .to_string()
        };
        let (source_uid, _) = repo
            .register_plan(&scenario(7, "source-"), "source-")
            .unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        repo.append_run(
            &source_uid,
            &"ab".repeat(32),
            vec![
                Episode {
                    task: "source-t1".into(),
                    agent: "a0".into(),
                    answer: "observed original".into(),
                    correct: true,
                },
                Episode {
                    task: "source-t2".into(),
                    agent: "a1".into(),
                    answer: "other source".into(),
                    correct: true,
                },
            ],
        )
        .unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        let (target_uid, _) = repo
            .register_plan(&scenario(8, "target-"), "target-")
            .unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        let secret = capability().unwrap();
        repo.authorize_target(vec![grant(
            &source_uid,
            "source-t1",
            &target_uid,
            "target-t1",
            &secret,
        )])
        .unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        repo.revoke("a0", &target_uid, "target-t1").unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        let prior = SourceId {
            uid: source_uid.clone(),
            task: "source-t1".into(),
        };
        let replacement = SourceId {
            uid: "replacement".into(),
            task: "replacement-t1".into(),
        };
        let mut next = repo.active.clone();
        next.parent = Some(repo.active_id.clone());
        next.plans.push(plan(
            "replacement",
            "replacement-t1",
            "q7-1",
            now_ns().unwrap(),
        ));
        repo.publish(next).unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        repo.append_run(
            "replacement",
            &"cd".repeat(32),
            vec![Episode {
                task: "replacement-t1".into(),
                agent: "a0".into(),
                answer: "observed correction".into(),
                correct: true,
            }],
        )
        .unwrap();
        assert_parent(&repo, &parent);
        parent = repo.active_id().to_owned();

        repo.supersede(prior.clone(), replacement.clone()).unwrap();
        assert_parent(&repo, &parent);
        let reopened = Repository::open(&root).unwrap();
        assert_eq!(
            reopened.active.successors,
            vec![(prior.clone(), replacement)]
        );
        assert_eq!(reopened.active.withdrawn, vec![prior]);
        parent = repo.active_id().to_owned();

        repo.retract(&source_uid, "source-t2").unwrap();
        assert_parent(&repo, &parent);
        fs::remove_dir_all(root).unwrap();
    }

    /// An adapter-plan mismatch is reported with the adapter failure variant.
    #[test]
    fn authoritative_scan_mismatch_returns_repository_adapter() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let current_epoch = hex(identity(b"current epoch"));
        let mut port = CasePort {
            repository: &mut repository,
            epoch_id: current_epoch,
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        };
        let plan = query::Plan {
            repository_identity: identity(b"repository"),
            epoch: EpochIdentity::from_content(identity(b"other epoch")),
            principal_identity: identity(b"a0"),
            authority_decision_identity: identity(b"authority"),
            filters: Filters {
                identity: identity(b"filters"),
                families: vec![ArtifactFamily::Episode],
                scope: DomainText::parse("scope", "old:t1").unwrap(),
                valid_time: ValidTime {
                    from: None,
                    until: None,
                },
                statuses: vec![ArtifactStatus::Active],
                sensitivity_ceiling: Sensitivity::Internal,
                fields: FIELDS.to_vec(),
            },
            bounds: Bounds {
                page_items: 1,
                total_items: 1,
            },
            policy_identity: identity(b"policy"),
            ordering_identity: identity(b"ordering"),
            continuation: None,
            max_scan_items: 1,
        };
        assert_eq!(
            port.authoritative_scan(&plan).unwrap_err(),
            OperationFailure::RepositoryAdapter
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn valid_receipt(epoch_id: &str, principal: &str) -> Receipt {
        Receipt {
            schema: "neural-stream.memory-repository-query-receipt.v1",
            repository_blake3: String::new(),
            epoch_blake3: epoch_id.into(),
            policy_blake3: String::new(),
            principal_blake3: hex(identity(principal.as_bytes())),
            authority_decision_blake3: String::new(),
            filters_blake3: String::new(),
            ordering_blake3: String::new(),
            page_items: 1,
            total_items: 1,
            continuation_blake3: None,
            boundary_content_blake3: None,
            boundary_artifact_id: None,
            authoritative_adapter_blake3: String::new(),
            accelerator_adapter_blake3: None,
            selected_source: crate::query::SelectedSource::Authoritative,
            fallback: None,
            results_blake3: String::new(),
            result_items: 1,
            exclusion_items: 0,
            truncated: false,
            complete: true,
            has_continuation: false,
            relevance_verified: false,
            non_claims: Vec::new(),
            receipt_blake3: String::new(),
        }
    }

    /// An incomplete receipt is rejected with the receipt failure variant.
    #[test]
    fn incomplete_receipt_returns_receipt_failure() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let epoch_id = repository.active_id().to_owned();
        let mut port = CasePort {
            repository: &mut repository,
            epoch_id: epoch_id.clone(),
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        };
        let mut receipt = valid_receipt(&epoch_id, "a0");
        receipt.complete = false;
        assert_eq!(port.record(&receipt), Err(OperationFailure::Receipt));
        fs::remove_dir_all(root).unwrap();
    }

    /// Failure to create the staged receipt is reported as a receipt failure.
    #[test]
    fn receipt_staging_failure_returns_receipt_failure() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let epoch_id = repository.active_id().to_owned();
        fs::remove_dir_all(&root).unwrap();
        let mut port = CasePort {
            repository: &mut repository,
            epoch_id: epoch_id.clone(),
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        };
        assert_eq!(
            port.record(&valid_receipt(&epoch_id, "a0")),
            Err(OperationFailure::Receipt)
        );
    }

    /// Failure to install the staged receipt is reported as a receipt failure.
    #[test]
    fn receipt_install_failure_returns_receipt_failure() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let epoch_id = repository.active_id().to_owned();
        fs::remove_dir(root.join("receipts")).unwrap();
        let mut port = CasePort {
            repository: &mut repository,
            epoch_id: epoch_id.clone(),
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        };
        assert_eq!(
            port.record(&valid_receipt(&epoch_id, "a0")),
            Err(OperationFailure::Receipt)
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// A query on a stale repository reloads the current epoch and its identity.
    #[test]
    fn query_refreshes_active_epoch_and_its_identity() {
        let root = root();
        let mut writer = Repository::new(&root).unwrap();
        let mut initial = writer.active.clone();
        initial.parent = Some(writer.active_id.clone());
        initial.plans = vec![
            plan("old", "t1", "Osprey", 10),
            plan("target", "later1-t1", "Plover", 30),
        ];
        initial.runs = vec![run("old", "t1", "observed old", 20)];
        writer.publish(initial).unwrap();
        let mut stale = Repository::open(&root).unwrap();
        let secret = capability().unwrap();
        writer
            .authorize_target(vec![grant("old", "t1", "target", "later1-t1", &secret)])
            .unwrap();
        let current_id = writer.active_id().to_owned();

        let (episode, receipt) = stale
            .query(
                "a0",
                ("target", "later1-t1"),
                ("old", "t1"),
                &current_id,
                &secret,
            )
            .unwrap();
        assert_eq!(episode.answer, "observed old");
        assert!(is_hash(&receipt));
        assert_eq!(stale.active_id(), current_id);
        fs::remove_dir_all(root).unwrap();
    }

    fn run_test_child(test_name: &str, marker: &str, ignore_xfsz: bool) {
        let script = if ignore_xfsz {
            "trap '' XFSZ; exec \"$@\""
        } else {
            "exec \"$@\""
        };
        // Capture the child's report through pipes: under RLIMIT_FSIZE it cannot
        // write to an inherited stdout that is a regular file, such as a log.
        let output = Command::new("sh")
            .arg("-c")
            .arg(script)
            .arg("sh")
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", test_name, "--nocapture"])
            .env(marker, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "the isolated test child failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // Immutable writes must report a real short-write failure.
    #[test]
    fn immutable_and_install_write_failures_are_returned() {
        const CHILD: &str = "CASE_SERVICE_FILE_SIZE_CHILD";
        if std::env::var_os(CHILD).is_some() {
            use rustix::process::{Resource, Rlimit};

            let limit = rustix::process::getrlimit(Resource::Fsize);
            rustix::process::setrlimit(
                Resource::Fsize,
                Rlimit {
                    current: Some(0),
                    maximum: limit.maximum,
                },
            )
            .unwrap();
            let root = root();
            private_dir(&root).unwrap();
            let mut control = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(root.join("control"))
                .unwrap();
            let write_error = control.write_all(b"blocked").unwrap_err();
            assert_eq!(write_error.kind(), std::io::ErrorKind::FileTooLarge);
            let expected = write_error.to_string();
            assert_eq!(
                immutable(&root.join("immutable"), b"blocked"),
                Err(expected.clone())
            );
            assert_eq!(
                install_immutable(&root.join("installed"), b"blocked"),
                Err(expected)
            );
            fs::remove_dir_all(root).unwrap();
            return;
        }

        run_test_child(
            "repository::tests::immutable_and_install_write_failures_are_returned",
            CHILD,
            true,
        );
    }

    // An opened proc-mem source can fail while reading, and the copy must fail too.
    #[test]
    fn generator_copy_returns_a_source_read_error() {
        let mut source = File::open("/proc/self/mem").unwrap();
        let mut byte = [0u8; 1];
        let expected = source.read(&mut byte).unwrap_err();
        assert_eq!(
            expected.raw_os_error(),
            Some(rustix::io::Errno::IO.raw_os_error())
        );

        let root = root();
        private_dir(&root).unwrap();
        assert_eq!(
            copy_generator(Path::new("/proc/self/mem"), &root.join("copy")),
            Err(expected.to_string())
        );
        fs::remove_dir_all(root).unwrap();
    }

    // Immutable installation must return a failed atomic rename onto a directory.
    #[test]
    fn immutable_install_returns_rename_errors() {
        let root = root();
        private_dir(&root).unwrap();
        let target = root.join("target");
        fs::create_dir(&target).unwrap();
        let probe = root.join("rename-probe");
        fs::write(&probe, b"probe").unwrap();
        let expected = fs::rename(&probe, &target).unwrap_err().to_string();
        fs::remove_file(probe).unwrap();

        assert_eq!(install_immutable(&target, b"bytes"), Err(expected));
        fs::remove_dir_all(root).unwrap();
    }

    // A pre-existing public root is not a fresh private repository.
    #[test]
    fn repository_new_rejects_a_preexisting_public_root() {
        let root = root();
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        let expected = private_dir(&root).unwrap_err();
        assert_eq!(Repository::new(&root).err(), Some(expected));
        assert!(!root.join("active").exists());
        fs::remove_dir_all(root).unwrap();
    }

    // The initial epoch publication error must not be discarded by construction.
    #[test]
    fn repository_new_returns_epoch_path_length_errors() {
        let mut parent = std::env::temp_dir().join(format!(
            "case-long-root-{}-{}",
            std::process::id(),
            hash(&capability().unwrap())
        ));
        fs::create_dir(&parent).unwrap();
        let desired_len = 4_000;
        loop {
            let remaining = desired_len - parent.as_os_str().len() - 1;
            if remaining <= 200 {
                let root = parent.join("r".repeat(remaining));
                let result = Repository::new(&root);
                let oversized = root.join("epochs").join(format!(
                    ".{}.next.{}",
                    "a".repeat(64),
                    "b".repeat(64)
                ));
                let expected = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(oversized)
                    .unwrap_err()
                    .to_string();
                assert_eq!(result.err(), Some(expected));
                fs::remove_dir_all(root).unwrap();
                fs::remove_dir_all(
                    parent
                        .ancestors()
                        .find(|path| {
                            path.file_name().is_some_and(|name| {
                                name.to_string_lossy().starts_with("case-long-root-")
                            })
                        })
                        .unwrap(),
                )
                .unwrap();
                return;
            }
            let next = parent.join("x".repeat((remaining - 2).min(200)));
            fs::create_dir(&next).unwrap();
            parent = next;
        }
    }

    // A protected epoch directory must reject a failed immutable installation.
    #[test]
    fn publish_returns_epoch_install_permission_errors() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let mut next = repository.active.clone();
        next.parent = Some(repository.active_id.clone());
        next.plans.push(plan("permission", "t1", "Osprey", 1));
        let previous = repository.active_id().to_owned();
        let epochs = root.join("epochs");
        fs::set_permissions(&epochs, fs::Permissions::from_mode(0o500)).unwrap();
        let expected = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(epochs.join("permission-probe"))
            .unwrap_err()
            .to_string();

        assert_eq!(repository.publish(next), Err(expected));
        assert_eq!(repository.active_id(), previous);
        fs::set_permissions(&epochs, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    // Failure to create the active-pointer candidate must propagate before rename.
    #[test]
    fn publish_returns_active_candidate_permission_errors() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let mut next = repository.active.clone();
        next.parent = Some(repository.active_id.clone());
        next.plans.push(plan("active", "t1", "Osprey", 1));
        let previous = repository.active_id().to_owned();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o500)).unwrap();
        let expected = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join("permission-probe"))
            .unwrap_err()
            .to_string();

        assert_eq!(repository.publish(next), Err(expected));
        assert_eq!(repository.active_id(), previous);
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    // An active-pointer rename onto a directory must not report publication success.
    #[test]
    fn publish_returns_active_pointer_rename_errors() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let previous = repository.active_id().to_owned();
        let active = root.join("active");
        fs::remove_file(&active).unwrap();
        fs::create_dir(&active).unwrap();
        let probe = root.join("rename-probe");
        fs::write(&probe, b"probe").unwrap();
        let expected = fs::rename(&probe, &active).unwrap_err().to_string();
        fs::remove_file(probe).unwrap();
        let mut next = repository.active.clone();
        next.parent = Some(previous.clone());
        next.plans.push(plan("rename", "t1", "Osprey", 1));

        assert_eq!(repository.publish(next), Err(expected));
        assert_eq!(repository.active_id(), previous);
        fs::remove_dir_all(root).unwrap();
    }

    // A generator install path occupied by a directory must not be treated as installed.
    #[test]
    fn generator_install_returns_rename_errors() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let artifact = root.join("artifact.bin");
        let source = root.join("source.rs");
        fs::write(&artifact, b"#!/bin/sh\nexit 0\n").unwrap();
        fs::write(&source, b"fn generated() {}\n").unwrap();
        let installed = root.join(format!(
            "generator.{}.bin",
            hash(&fs::read(&artifact).unwrap())
        ));
        fs::create_dir(&installed).unwrap();
        let probe = root.join("rename-probe");
        fs::write(&probe, b"probe").unwrap();
        let expected = fs::rename(&probe, &installed).unwrap_err().to_string();
        fs::remove_file(probe).unwrap();

        assert_eq!(
            repository.register_generator(&artifact, &source, 1, 1),
            Err(expected)
        );
        fs::remove_dir_all(root).unwrap();
    }

    // Receipt persistence must fail when its entry directory cannot be opened for syncing.
    #[test]
    fn receipt_record_returns_receipt_directory_open_errors() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let epoch_id = repository.active_id().to_owned();
        let receipts = root.join("receipts");
        fs::set_permissions(&receipts, fs::Permissions::from_mode(0o300)).unwrap();
        let mut port = CasePort {
            repository: &mut repository,
            epoch_id: epoch_id.clone(),
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        };

        assert_eq!(
            port.record(&valid_receipt(&epoch_id, "a0")),
            Err(OperationFailure::Receipt)
        );
        fs::set_permissions(&receipts, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    /// Two valid receipts for the active epoch whose bytes differ.
    fn receipt_pair(repository: &Repository) -> (Receipt, Receipt) {
        let epoch_id = repository.active_id();
        let mut first = valid_receipt(epoch_id, "a0");
        first.receipt_blake3 = hash(b"first receipt");
        let mut second = valid_receipt(epoch_id, "a0");
        second.receipt_blake3 = hash(b"second receipt");
        (first, second)
    }

    /// A receipt port over the repository's active epoch.
    fn receipt_port(repository: &mut Repository) -> CasePort<'_> {
        let epoch_id = repository.active_id().to_owned();
        CasePort {
            repository,
            epoch_id,
            principal: "a0".into(),
            source_uid: "old".into(),
            source_task: "t1".into(),
            episode: Episode {
                task: "t1".into(),
                agent: "a0".into(),
                answer: "answer".into(),
                correct: true,
            },
        }
    }

    /// A receipt renamed into `receipts/` keeps its ID when the directory sync
    /// after the rename fails: the next receipt takes the next ID instead of
    /// replacing it, so no receipt ID is reused.
    #[test]
    fn an_installed_receipt_keeps_its_id_when_the_sync_fails() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let (first, second) = receipt_pair(&repository);
        let receipts = root.join("receipts");
        let mut port = receipt_port(&mut repository);

        fs::set_permissions(&receipts, fs::Permissions::from_mode(0o300)).unwrap();
        assert_eq!(port.record(&first), Err(OperationFailure::Receipt));
        fs::set_permissions(&receipts, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(port.repository.next_receipt, 1);
        assert_eq!(port.record(&second), Ok(()));
        assert_eq!(port.repository.next_receipt, 2);
        assert_eq!(
            fs::read(receipts.join("0000000000000000.json")).unwrap(),
            serde_json::to_vec(&first).unwrap()
        );
        assert_eq!(
            fs::read(receipts.join("0000000000000001.json")).unwrap(),
            serde_json::to_vec(&second).unwrap()
        );
        assert_eq!(Repository::open(&root).unwrap().next_receipt, 2);
        fs::remove_dir_all(root).unwrap();
    }

    /// The last ID is refused before anything is installed: a receipt written
    /// there could not advance the allocator, so the next one would replace it.
    #[test]
    fn an_exhausted_receipt_allocator_installs_nothing() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let (first, second) = receipt_pair(&repository);
        let receipts = root.join("receipts");
        let mut port = receipt_port(&mut repository);

        port.repository.next_receipt = u64::MAX - 1;
        assert_eq!(port.record(&first), Ok(()));
        assert_eq!(port.repository.next_receipt, u64::MAX);
        assert_eq!(port.record(&second), Err(OperationFailure::Receipt));
        assert_eq!(port.repository.next_receipt, u64::MAX);
        let names: Vec<_> = fs::read_dir(&receipts)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["fffffffffffffffe.json"]);
        assert_eq!(
            fs::read(receipts.join("fffffffffffffffe.json")).unwrap(),
            serde_json::to_vec(&first).unwrap()
        );
        assert_eq!(Repository::open(&root).unwrap().next_receipt, u64::MAX);
        fs::remove_dir_all(root).unwrap();
    }

    // Capability generation must report an unavailable random-device descriptor.
    #[test]
    fn capability_returns_random_device_open_errors() {
        const CHILD: &str = "CASE_SERVICE_NOFILE_CHILD";
        if std::env::var_os(CHILD).is_some() {
            use rustix::process::{Resource, Rlimit};

            let limit = rustix::process::getrlimit(Resource::Nofile);
            rustix::process::setrlimit(
                Resource::Nofile,
                Rlimit {
                    current: Some(0),
                    maximum: limit.maximum,
                },
            )
            .unwrap();
            let expected = File::open("/dev/urandom").unwrap_err().to_string();
            assert_eq!(capability(), Err(expected));
            return;
        }

        run_test_child(
            "repository::tests::capability_returns_random_device_open_errors",
            CHILD,
            false,
        );
    }
}

#[cfg(test)]
mod busy_pin_tests {
    use super::*;

    /// A descriptor still open for writing makes the kernel refuse `exec` with
    /// `ETXTBSY`. The refusal must be retried a bounded number of times and then
    /// reported as the kernel states it.
    ///
    /// Recovery inside the retry window is a microsecond `fork`/`exec` race that
    /// no test can time deterministically: a release thread delayed by host load
    /// makes the window close after every attempt, so this asserts the retry
    /// budget itself. The backoff spends about 255 milliseconds in eight waits
    /// before reporting, and a build without the retry returns at once.
    #[test]
    fn persistently_busy_pin_is_retried_within_a_bounded_budget() {
        let root = std::env::temp_dir().join(format!(
            "neural-busy-pin-{}-{}",
            std::process::id(),
            hash(&capability().unwrap())
        ));
        fs::create_dir_all(&root).unwrap();
        let generator = root.join("busy-generator");
        fs::write(&generator, b"#!/bin/sh\nexec printf 'ready'\n").unwrap();
        let writer = fs::OpenOptions::new().write(true).open(&generator).unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o500)).unwrap();
        let started = Instant::now();
        let output = bounded_generator_output(&generator, 17, Duration::from_secs(3));
        let elapsed = started.elapsed();
        drop(writer);
        assert_eq!(output, Err("Text file busy (os error 26)".to_string()));
        assert!(elapsed >= Duration::from_millis(200));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn closed_pin_runs_and_returns_its_bytes() {
        let root = std::env::temp_dir().join(format!(
            "neural-closed-pin-{}-{}",
            std::process::id(),
            hash(&capability().unwrap())
        ));
        fs::create_dir_all(&root).unwrap();
        let generator = root.join("closed-generator");
        fs::write(&generator, b"#!/bin/sh\nexec printf 'ready'\n").unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(
            bounded_generator_output(&generator, 17, Duration::from_secs(3)),
            Ok(b"ready".to_vec())
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
