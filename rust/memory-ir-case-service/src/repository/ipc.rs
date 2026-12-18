//! Same-UID local creator/coordinator IPC. Only plans regenerated from an
//! issuer-authenticated, immutable synthetic TRAIN generator may run; source
//! outcomes must match those plans, and later targets need scoped grants.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Episode, Grant, Plan, Repository, SourceId, capability, now_s};

const MAX_REQUEST: usize = 8 * 1024 * 1024;
const GRANT_SECONDS: i64 = 3600;
/// Time a peer has to deliver one whole request frame, length and body.
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    source_task: String,
    target_task: String,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    RegisterGenerator {
        owner_key: String,
        artifact_path: String,
        source_path: String,
        seed_first: u64,
        seed_last: u64,
    },
    RegisterPlan {
        owner_key: String,
        scenario_json: String,
        task_prefix: String,
    },
    AppendRun {
        owner_key: String,
        uid: String,
        trace: String,
        summary_json: String,
    },
    AuthorizeTarget {
        owner_key: String,
        source_uid: String,
        target_uid: String,
        links: Vec<Link>,
    },
    Query {
        principal: String,
        target_uid: String,
        target_task: String,
        source_uid: String,
        source_task: String,
        epoch: String,
        capability: String,
    },
    Revoke {
        owner_key: String,
        principal: String,
        target_uid: String,
        target_task: String,
    },
    Retract {
        owner_key: String,
        source_uid: String,
        source_task: String,
    },
    Supersede {
        owner_key: String,
        prior: SourceId,
        replacement: SourceId,
    },
}

impl Request {
    /// Return the owner key this request presents, when it mutates.
    ///
    /// Reads authenticate with a per-grant capability instead, so the owner check
    /// runs once here rather than once per mutating arm.
    fn owner_key(&self) -> Option<&str> {
        match self {
            Self::RegisterGenerator { owner_key, .. }
            | Self::RegisterPlan { owner_key, .. }
            | Self::AppendRun { owner_key, .. }
            | Self::AuthorizeTarget { owner_key, .. }
            | Self::Revoke { owner_key, .. }
            | Self::Retract { owner_key, .. }
            | Self::Supersede { owner_key, .. } => Some(owner_key),
            Self::Query { .. } => None,
        }
    }
}

#[derive(Serialize)]
struct IssuedCapability {
    principal: String,
    target_uid: String,
    target_task: String,
    source_uid: String,
    source_task: String,
    capability: String,
}

#[derive(Serialize)]
struct Response {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    uid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    epoch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capabilities: Option<Vec<IssuedCapability>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    episode: Option<Episode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_uid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'static str>,
}

impl Response {
    fn unavailable() -> Self {
        Self {
            ok: false,
            uid: None,
            epoch: None,
            capabilities: None,
            episode: None,
            source_uid: None,
            receipt: None,
            error: Some("unavailable"),
        }
    }
    fn rotated(epoch: String) -> Self {
        Self {
            ok: true,
            uid: None,
            epoch: Some(epoch),
            capabilities: None,
            episode: None,
            source_uid: None,
            receipt: None,
            error: None,
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    use std::fmt::Write as _;
    for byte in bytes {
        write!(&mut result, "{byte:02x}").expect("hex string");
    }
    result
}
fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
fn from_hex(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let digit = |b: u8| -> Option<u8> {
            match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                _ => None,
            }
        };
        out[i] = digit(pair[0])? * 16 + digit(pair[1])?;
    }
    Some(out)
}
fn verified_owner(candidate: &str, key: &[u8; 32]) -> bool {
    // Compare the decoded bytes directly: hashing both sides first would only
    // compare the same 32 bytes again after two extra BLAKE3 passes.
    from_hex(candidate).is_some_and(|candidate| candidate == *key)
}
/// A JSON object read into the named fields of `T`.
///
/// A derived struct refuses a repeated field instead of letting its last value
/// stand, but it also reads a JSON array as its fields in order; this accepts
/// only an object, so evidence is read by field name alone.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);

        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Fields<T> {
            type Value = T;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }

        deserializer
            .deserialize_map(Fields(std::marker::PhantomData))
            .map(Object)
    }
}

/// One trace line, by the fields the gate reads; other fields are ignored.
#[derive(Default, Deserialize)]
#[serde(default)]
struct TraceEvent {
    event: Value,
    backend: Value,
    origin: Value,
    root: Value,
    task: Value,
    agent: Value,
    answer: Value,
    status: Value,
}

/// The completed run summary, by the fields the gate reads.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Summary {
    scenario: Value,
    seed: Value,
    label: Option<Object<SummaryLabel>>,
    timed_out: Value,
    tasks: Option<Vec<Object<SummaryRow>>>,
}

/// The summary's run label.
#[derive(Default, Deserialize)]
#[serde(default)]
struct SummaryLabel {
    backend: Value,
}

/// One task outcome of the summary.
#[derive(Default, Deserialize)]
#[serde(default)]
struct SummaryRow {
    id: Value,
    assignee: Value,
    answer: Value,
    cancelled: Value,
    completions: Value,
    correct: Value,
}

/// The string a named evidence field holds.
fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value.as_str().ok_or_else(|| format!("missing {name}"))
}

/// Examine the actual full trace and completed summary of a previously
/// registered plan. This never accepts an imported or unregistered source UID.
///
/// Each trace line and the summary must first parse as a `Value`, so a part the
/// gate does not read must still be valid JSON (no lone surrogate, no number out
/// of range), and a line that parses to anything but an object is no event and
/// is skipped. Every event, the summary, its label and each row are then read
/// as objects, from the same text, by the fields named above, so a field that
/// appears twice is refused rather than read by its last value, which a `Value`
/// would keep.
fn completed_run(
    plan: &Plan,
    trace: &str,
    summary_json: &str,
) -> Result<(String, Vec<Episode>), String> {
    if trace.len() > MAX_REQUEST || trace.is_empty() {
        return Err("invalid trace length".into());
    }
    serde_json::from_str::<Value>(summary_json).map_err(|e| e.to_string())?;
    let Object(summary) =
        serde_json::from_str::<Object<Summary>>(summary_json).map_err(|e| e.to_string())?;
    let backend = summary
        .label
        .as_ref()
        .map_or(&Value::Null, |Object(label)| &label.backend);
    if summary.scenario != "cooperative-2"
        || summary.seed != plan.seed
        || text(backend, "backend")? != "deterministic-test"
        || summary.timed_out != false
    {
        return Err("completed run differs from registered synthetic plan".into());
    }
    let assigned: BTreeMap<_, _> = plan
        .assignments
        .iter()
        .map(|a| (a.task.as_str(), a.assignee.as_str()))
        .collect();
    let mut started = false;
    let mut root_assignments = BTreeSet::new();
    let mut completed = BTreeMap::new();
    for line in trace.lines() {
        if !serde_json::from_str::<Value>(line)
            .map_err(|e| e.to_string())?
            .is_object()
        {
            continue;
        }
        let Object(event) =
            serde_json::from_str::<Object<TraceEvent>>(line).map_err(|e| e.to_string())?;
        match event.event.as_str() {
            Some("agent_started") => {
                if text(&event.backend, "backend")? != "deterministic-test" {
                    return Err("different backend".into());
                }
                started = true;
            }
            Some("task_assigned") if event.origin == "root" => {
                let (id, agent) = (text(&event.task, "task")?, text(&event.agent, "agent")?);
                if assigned.get(id) != Some(&agent) || !root_assignments.insert(id.to_owned()) {
                    return Err("trace root assignment mismatch".into());
                }
            }
            Some("task_completed") if event.root == true => {
                let (id, agent, answer) = (
                    text(&event.task, "task")?,
                    text(&event.agent, "agent")?,
                    text(&event.answer, "answer")?,
                );
                if assigned.get(id) != Some(&agent)
                    || event.status != "Completed"
                    || completed.insert(id.to_owned(), answer.to_owned()).is_some()
                {
                    return Err("trace root completion mismatch".into());
                }
            }
            _ => {}
        }
    }
    if !started || root_assignments.len() != assigned.len() || completed.len() != assigned.len() {
        return Err("run lacks exact registered root evidence".into());
    }
    let rows = summary.tasks.ok_or("missing outcome summary")?;
    let mut episodes = Vec::with_capacity(rows.len());
    let mut seen = BTreeSet::new();
    for Object(row) in &rows {
        let (task, agent, answer) = (
            text(&row.id, "id")?,
            text(&row.assignee, "assignee")?,
            text(&row.answer, "answer")?,
        );
        if !seen.insert(task)
            || assigned.get(task) != Some(&agent)
            || completed.get(task).map(String::as_str) != Some(answer)
            || row.cancelled != false
            || row.completions != 1
        {
            return Err("summary not backed by completed trace".into());
        }
        let correct = row.correct.as_bool().ok_or("missing actual correctness")?;
        episodes.push(Episode {
            task: task.into(),
            agent: agent.into(),
            answer: answer.into(),
            correct,
        });
    }
    if seen.len() != assigned.len() {
        return Err("missing registered outcome".into());
    }
    Ok((hash(trace.as_bytes()), episodes))
}

fn handle(
    repository: &mut Repository,
    owner: &[u8; 32],
    request: Request,
) -> Result<Response, String> {
    if let Some(candidate) = request.owner_key()
        && !verified_owner(candidate, owner)
    {
        return Err("unauthorized".into());
    }
    match request {
        Request::RegisterGenerator {
            owner_key: _,
            artifact_path,
            source_path,
            seed_first,
            seed_last,
        } => repository
            .register_generator(
                Path::new(&artifact_path),
                Path::new(&source_path),
                seed_first,
                seed_last,
            )
            .map(Response::rotated),
        Request::RegisterPlan {
            owner_key: _,
            scenario_json,
            task_prefix,
        } => {
            let (uid, epoch) = repository.register_plan(&scenario_json, &task_prefix)?;
            Ok(Response {
                uid: Some(uid),
                ..Response::rotated(epoch)
            })
        }
        Request::AppendRun {
            owner_key: _,
            uid,
            trace,
            summary_json,
        } => {
            let plan = repository.plan(&uid).ok_or("unregistered source UID")?;
            let (trace_hash, episodes) = completed_run(plan, &trace, &summary_json)?;
            repository
                .append_run(&uid, &trace_hash, episodes)
                .map(Response::rotated)
        }
        Request::AuthorizeTarget {
            owner_key: _,
            source_uid,
            target_uid,
            links,
        } => {
            let expiry = now_s()?
                .checked_add(GRANT_SECONDS)
                .ok_or("expiry overflow")?;
            let target = repository
                .plan(&target_uid)
                .ok_or("unregistered target plan")?;
            let mut grants = Vec::with_capacity(links.len());
            let mut capabilities = Vec::with_capacity(links.len());
            for link in links {
                let principal = target
                    .assignments
                    .iter()
                    .find(|a| a.task == link.target_task)
                    .ok_or("unassigned target task")?
                    .assignee
                    .clone();
                let secret = capability()?;
                grants.push(Grant {
                    principal: principal.clone(),
                    target_uid: target_uid.clone(),
                    target_task: link.target_task.clone(),
                    source_uid: source_uid.clone(),
                    source_task: link.source_task.clone(),
                    capability_blake3: hash(&secret),
                    valid_until: expiry,
                });
                capabilities.push(IssuedCapability {
                    principal,
                    target_uid: target_uid.clone(),
                    target_task: link.target_task,
                    source_uid: source_uid.clone(),
                    source_task: link.source_task,
                    capability: hex(&secret),
                });
            }
            let epoch = repository.authorize_target(grants)?;
            Ok(Response {
                capabilities: Some(capabilities),
                ..Response::rotated(epoch)
            })
        }
        Request::Query {
            principal,
            target_uid,
            target_task,
            source_uid,
            source_task,
            epoch,
            capability,
        } => {
            let secret = from_hex(&capability).ok_or("invalid capability")?;
            let (episode, receipt) = repository.query(
                &principal,
                (&target_uid, &target_task),
                (&source_uid, &source_task),
                &epoch,
                &secret,
            )?;
            Ok(Response {
                episode: Some(episode),
                source_uid: Some(source_uid),
                receipt: Some(receipt),
                ..Response::rotated(epoch)
            })
        }
        Request::Revoke {
            owner_key: _,
            principal,
            target_uid,
            target_task,
        } => repository
            .revoke(&principal, &target_uid, &target_task)
            .map(Response::rotated),
        Request::Retract {
            owner_key: _,
            source_uid,
            source_task,
        } => repository
            .retract(&source_uid, &source_task)
            .map(Response::rotated),
        Request::Supersede {
            owner_key: _,
            prior,
            replacement,
        } => repository
            .supersede(prior, replacement)
            .map(Response::rotated),
    }
}

/// A peer's request stream under one deadline for the whole frame.
///
/// Each read waits only for what is left of the deadline, so a peer that sends
/// a byte at a time, every byte inside a per-read timeout, cannot hold the
/// single-threaded service past it. Once the deadline has passed the timeout is
/// zero, which `set_read_timeout` refuses, so no read starts after it.
struct RequestReader<'a> {
    stream: &'a mut UnixStream,
    deadline: Instant,
}

impl Read for RequestReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.stream.set_read_timeout(Some(
            self.deadline.saturating_duration_since(Instant::now()),
        ))?;
        self.stream.read(buffer)
    }
}

fn exchange(
    stream: &mut UnixStream,
    repository: &mut Repository,
    owner: &[u8; 32],
) -> Result<(), String> {
    let peer = rustix::net::sockopt::socket_peercred(&*stream).map_err(|e| e.to_string())?;
    if peer.uid != rustix::process::geteuid() {
        return Err("peer uid rejected".into());
    }
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let mut incoming = RequestReader {
        stream: &mut *stream,
        deadline: Instant::now() + REQUEST_DEADLINE,
    };
    let mut length = [0u8; 4];
    incoming
        .read_exact(&mut length)
        .map_err(|e| e.to_string())?;
    let size = u32::from_be_bytes(length) as usize;
    if size == 0 || size > MAX_REQUEST {
        return Err("invalid frame".into());
    }
    let mut bytes = vec![0; size];
    incoming.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let result = serde_json::from_slice::<Request>(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|request| handle(repository, owner, request))
        .unwrap_or_else(|_| Response::unavailable());
    let reply = serde_json::to_vec(&result).map_err(|e| e.to_string())?;
    let len = u32::try_from(reply.len()).map_err(|e| e.to_string())?;
    stream
        .write_all(&len.to_be_bytes())
        .and_then(|_| stream.write_all(&reply))
        .map_err(|e| e.to_string())
}

/// Serve the private AGPL repository. A missing root is created complete with
/// its issuer key under a staging name and only then renamed into place. A
/// stale socket can be replaced only after confirming it is a socket in this
/// owner-private directory and no live service answers; unrelated files are
/// never deleted.
pub fn serve(root: &Path) -> Result<(), String> {
    let (mut repository, owner) = if root.exists() {
        let metadata = fs::symlink_metadata(root).map_err(|e| e.to_string())?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err("repository is not private".into());
        }
        let key = super::read_persisted(&root.join("issuer.key"), 32, "invalid stored issuer key")?;
        let key: [u8; 32] = key.try_into().map_err(|_| "invalid stored issuer key")?;
        (Repository::open(root)?, key)
    } else {
        // A root without its key could never be served, so a first start lays
        // out the key and then the repository under a fresh staging name beside
        // the root and renames the whole directory into place. A start that
        // stops before that leaves no root, only an inert staging directory, and
        // the next start begins again.
        let owner = capability()?;
        let name = root.file_name().ok_or("repository root has no name")?;
        let staged = root.with_file_name(format!(
            ".{}.next.{}",
            name.to_string_lossy(),
            hash(&capability()?)
        ));
        super::private_dir(&staged)?;
        let built = super::install_immutable(&staged.join("issuer.key"), &owner)
            .and_then(|()| Repository::initialize(&staged))
            .and_then(|_| fs::rename(&staged, root).map_err(|e| e.to_string()));
        if let Err(error) = built {
            let _ = fs::remove_dir_all(&staged);
            return Err(error);
        }
        let parent = root
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|e| e.to_string())?;
        (Repository::open(root)?, owner)
    };
    let socket = root.join("case-memory.sock");
    if socket.exists() {
        if !fs::symlink_metadata(&socket)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_socket()
            || UnixStream::connect(&socket).is_ok()
        {
            return Err("existing socket is not a stale service socket".into());
        }
        fs::remove_file(&socket).map_err(|e| e.to_string())?;
    }
    let listener = UnixListener::bind(&socket).map_err(|e| e.to_string())?;
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    eprintln!("case-memory-service ready: {}", socket.display());
    for incoming in listener.incoming() {
        let mut stream = incoming.map_err(|e| e.to_string())?;
        let _ = exchange(&mut stream, &mut repository, &owner);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;

    use super::*;
    use serde_json::json;

    use crate::repository::Assignment;

    fn root() -> PathBuf {
        // Short enough that `<root>/case-memory.sock` fits in `sockaddr_un`.
        let unique = hash(&capability().unwrap());
        std::env::temp_dir().join(format!("nji-{}-{}", std::process::id(), &unique[..12]))
    }

    fn plan() -> Plan {
        Plan {
            uid: "train-1".into(),
            generator_manifest_blake3: hash(b"manifest"),
            scenario_blake3: hash(b"scenario"),
            seed: 7,
            generated_at_ns: 1,
            assignments: vec![
                Assignment {
                    task: "train-t1".into(),
                    assignee: "a0".into(),
                    question_blake3: hash(b"question one"),
                },
                Assignment {
                    task: "train-t2".into(),
                    assignee: "a1".into(),
                    question_blake3: hash(b"question two"),
                },
            ],
        }
    }

    fn trace_lines() -> Vec<Value> {
        vec![
            json!({"event": "agent_started", "backend": "deterministic-test"}),
            json!({"event": "task_assigned", "origin": "root", "task": "train-t1", "agent": "a0"}),
            json!({"event": "task_assigned", "origin": "root", "task": "train-t2", "agent": "a1"}),
            json!({"event": "task_completed", "root": true, "task": "train-t1", "agent": "a0", "answer": "A", "status": "Completed"}),
            json!({"event": "task_completed", "root": true, "task": "train-t2", "agent": "a1", "answer": "B", "status": "Completed"}),
        ]
    }

    fn trace_of(lines: &[Value]) -> String {
        lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn summary_value() -> Value {
        json!({
            "scenario": "cooperative-2",
            "seed": 7,
            "label": {"backend": "deterministic-test"},
            "timed_out": false,
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "answer": "A", "cancelled": false, "completions": 1, "correct": true},
                {"id": "train-t2", "assignee": "a1", "answer": "B", "cancelled": false, "completions": 1, "correct": false},
            ],
        })
    }

    /// A trace that matches the registered plan and a summary backed by it are
    /// accepted, and the episode outcomes come from the summary alone.
    #[test]
    fn completed_run_accepts_observed_root_evidence() {
        let plan = plan();
        let trace = trace_of(&trace_lines());
        let (digest, episodes) =
            completed_run(&plan, &trace, &summary_value().to_string()).unwrap();
        assert_eq!(digest, hash(trace.as_bytes()));
        assert_eq!(episodes.len(), 2);
        assert_eq!(episodes[0].task, "train-t1");
        assert_eq!(episodes[0].agent, "a0");
        assert_eq!(episodes[0].answer, "A");
        assert!(episodes[0].correct);
        assert_eq!(episodes[1].task, "train-t2");
        assert!(!episodes[1].correct);
    }

    /// Root evidence must name the registered agent, finish with `Completed`, and
    /// fit the request ceiling.
    #[test]
    fn completed_run_refuses_substituted_or_unfinished_root_evidence() {
        let plan = plan();
        let summary = summary_value().to_string();

        let mut wrong_agent = trace_lines();
        wrong_agent[1]["agent"] = json!("a1");
        assert_eq!(
            completed_run(&plan, &trace_of(&wrong_agent), &summary).unwrap_err(),
            "trace root assignment mismatch"
        );

        let mut unfinished = trace_lines();
        unfinished[3]["status"] = json!("Cancelled");
        assert_eq!(
            completed_run(&plan, &trace_of(&unfinished), &summary).unwrap_err(),
            "trace root completion mismatch"
        );

        let oversized = "x".repeat(MAX_REQUEST + 1);
        assert_eq!(
            completed_run(&plan, &oversized, &summary).unwrap_err(),
            "invalid trace length"
        );

        let mut wrong_scenario = summary_value();
        wrong_scenario["scenario"] = json!("cooperative-1");
        assert_eq!(
            completed_run(
                &plan,
                &trace_of(&trace_lines()),
                &wrong_scenario.to_string()
            )
            .unwrap_err(),
            "completed run differs from registered synthetic plan"
        );
    }

    /// A summary row that names another assignee, or an outcome without the
    /// registered task, is not backed by the trace.
    #[test]
    fn completed_run_refuses_summaries_that_substitute_an_assignee() {
        let plan = plan();
        let trace = trace_of(&trace_lines());
        let mut foreign_agent = summary_value();
        foreign_agent["tasks"][0]["assignee"] = json!("a1");
        assert_eq!(
            completed_run(&plan, &trace, &foreign_agent.to_string()).unwrap_err(),
            "summary not backed by completed trace"
        );

        let mut extra_task = summary_value();
        extra_task["tasks"][1]["id"] = json!("train-t9");
        assert_eq!(
            completed_run(&plan, &trace, &extra_task.to_string()).unwrap_err(),
            "summary not backed by completed trace"
        );
    }

    /// Every divergence between the claimed evidence and the registered plan is
    /// refused with its own message.
    #[test]
    fn completed_run_refuses_evidence_that_differs_from_the_plan() {
        let plan = plan();
        let mut cases: Vec<(String, String, &str)> = Vec::new();

        cases.push((
            String::new(),
            summary_value().to_string(),
            "invalid trace length",
        ));

        let mut wrong_backend = trace_lines();
        wrong_backend[0]["backend"] = json!("other-backend");
        cases.push((
            trace_of(&wrong_backend),
            summary_value().to_string(),
            "different backend",
        ));

        let missing_assignment: Vec<Value> = trace_lines()
            .into_iter()
            .filter(|line| {
                !(line["event"] == json!("task_assigned") && line["task"] == json!("train-t2"))
            })
            .collect();
        cases.push((
            trace_of(&missing_assignment),
            summary_value().to_string(),
            "run lacks exact registered root evidence",
        ));

        let duplicated_assignment: Vec<Value> = {
            let mut lines = trace_lines();
            lines.push(
                json!({"event": "task_assigned", "origin": "root", "task": "train-t1", "agent": "a0"}),
            );
            lines
        };
        cases.push((
            trace_of(&duplicated_assignment),
            summary_value().to_string(),
            "trace root assignment mismatch",
        ));

        let mut wrong_seed = summary_value();
        wrong_seed["seed"] = json!(8);
        cases.push((
            trace_of(&trace_lines()),
            wrong_seed.to_string(),
            "completed run differs from registered synthetic plan",
        ));

        let mut timed_out = summary_value();
        timed_out["timed_out"] = json!(true);
        cases.push((
            trace_of(&trace_lines()),
            timed_out.to_string(),
            "completed run differs from registered synthetic plan",
        ));

        let mut wrong_answer = summary_value();
        wrong_answer["tasks"][0]["answer"] = json!("C");
        cases.push((
            trace_of(&trace_lines()),
            wrong_answer.to_string(),
            "summary not backed by completed trace",
        ));

        let mut cancelled = summary_value();
        cancelled["tasks"][0]["cancelled"] = json!(true);
        cases.push((
            trace_of(&trace_lines()),
            cancelled.to_string(),
            "summary not backed by completed trace",
        ));

        let mut retried = summary_value();
        retried["tasks"][0]["completions"] = json!(2);
        cases.push((
            trace_of(&trace_lines()),
            retried.to_string(),
            "summary not backed by completed trace",
        ));

        let mut short = summary_value();
        short["tasks"].as_array_mut().unwrap().pop();
        cases.push((
            trace_of(&trace_lines()),
            short.to_string(),
            "missing registered outcome",
        ));

        for (trace, summary, expected) in cases {
            assert_eq!(
                completed_run(&plan, &trace, &summary).unwrap_err(),
                expected,
                "trace {trace:?} summary {summary:?}"
            );
        }
    }

    /// The completion summary must identify the registered deterministic backend.
    #[test]
    fn completed_run_rejects_a_substituted_summary_backend() {
        let plan = plan();
        let mut summary = summary_value();
        summary["label"]["backend"] = json!("other-backend");
        assert_eq!(
            completed_run(&plan, &trace_of(&trace_lines()), &summary.to_string()).unwrap_err(),
            "completed run differs from registered synthetic plan"
        );
    }

    /// Root completion evidence cannot stand without an agent-started event.
    #[test]
    fn completed_run_requires_agent_start() {
        let plan = plan();
        let lines: Vec<_> = trace_lines()
            .into_iter()
            .filter(|line| line["event"] != "agent_started")
            .collect();
        assert_eq!(
            completed_run(&plan, &trace_of(&lines), &summary_value().to_string()).unwrap_err(),
            "run lacks exact registered root evidence"
        );
    }

    /// Every registered root task needs its completion event in the trace.
    #[test]
    fn completed_run_requires_every_root_completion() {
        let plan = plan();
        let lines: Vec<_> = trace_lines()
            .into_iter()
            .filter(|line| !(line["event"] == "task_completed" && line["task"] == "train-t2"))
            .collect();
        assert_eq!(
            completed_run(&plan, &trace_of(&lines), &summary_value().to_string()).unwrap_err(),
            "run lacks exact registered root evidence"
        );
    }

    /// A trace exactly at the request ceiling is read; one byte more is refused.
    #[test]
    fn trace_at_the_request_ceiling_is_accepted() {
        let plan = plan();
        let summary = summary_value().to_string();
        let mut trace = trace_of(&trace_lines());
        trace.push_str(&" ".repeat(MAX_REQUEST - trace.len()));
        assert!(completed_run(&plan, &trace, &summary).is_ok());
        trace.push(' ');
        assert_eq!(
            completed_run(&plan, &trace, &summary).unwrap_err(),
            "invalid trace length"
        );
    }

    /// A plan's exact task-to-agent assignment is required by the trace.
    #[test]
    fn completed_run_rejects_a_wrong_agent_for_a_completed_task() {
        let plan = plan();
        let mut lines = trace_lines();
        lines[3]["agent"] = json!("a1");
        assert_eq!(
            completed_run(&plan, &trace_of(&lines), &summary_value().to_string()).unwrap_err(),
            "trace root completion mismatch"
        );
    }

    /// A field the gate reads that appears twice is refused instead of letting
    /// its last value stand, in a trace event, the summary, its label or a row.
    /// Each case repeats a field so that its last value is the valid one.
    #[test]
    fn completed_run_refuses_a_repeated_field() {
        let plan = plan();
        let trace = trace_of(&trace_lines());
        let summary = summary_value().to_string();
        let repeat = |text: &str, field: &str, repeated: &str| {
            let changed = text.replacen(field, repeated, 1);
            assert_ne!(changed, text, "{field} must occur");
            changed
        };

        for (field, repeated, refusal) in [
            (
                r#""backend":"deterministic-test""#,
                r#""backend":"other","backend":"deterministic-test""#,
                "duplicate field `backend` at line 1 column 52",
            ),
            (
                r#""origin":"root","task":"train-t1""#,
                r#""origin":"root","task":"train-t9","task":"train-t1""#,
                "duplicate field `task` at line 1 column 65",
            ),
            (
                r#""answer":"A""#,
                r#""answer":"X","answer":"A""#,
                "duplicate field `answer` at line 1 column 90",
            ),
            (
                r#""answer":"A","status":"Completed""#,
                r#""answer":"A","status":"Cancelled","status":"Completed""#,
                "duplicate field `status` at line 1 column 111",
            ),
            (
                r#"{"event":"task_completed","root":true,"task":"train-t1""#,
                r#"{"event":"other","event":"task_completed","root":true,"task":"train-t1""#,
                "duplicate field `event` at line 1 column 24",
            ),
        ] {
            assert_eq!(
                completed_run(&plan, &repeat(&trace, field, repeated), &summary).err(),
                Some(refusal.to_owned()),
                "trace {repeated}"
            );
        }
        for (field, repeated, refusal) in [
            (
                r#""seed":7"#,
                r#""seed":8,"seed":7"#,
                "duplicate field `seed` at line 1 column 43",
            ),
            (
                r#""timed_out":false"#,
                r#""timed_out":true,"timed_out":false"#,
                "duplicate field `timed_out` at line 1 column 106",
            ),
            (
                r#""backend":"deterministic-test""#,
                r#""backend":"other","backend":"deterministic-test""#,
                "duplicate field `backend` at line 1 column 73",
            ),
            (
                r#""answer":"A""#,
                r#""answer":"X","answer":"A""#,
                "duplicate field `answer` at line 1 column 159",
            ),
            (
                r#""correct":true"#,
                r#""correct":false,"correct":true"#,
                "duplicate field `correct` at line 1 column 210",
            ),
        ] {
            assert_eq!(
                completed_run(&plan, &trace, &repeat(&summary, field, repeated)).err(),
                Some(refusal.to_owned()),
                "summary {repeated}"
            );
        }
    }

    /// Evidence is read by field name alone: fields the gate does not read are
    /// ignored, a trace line that is JSON but not an object is no event (not even
    /// an array that would name a completion by position) while a line that is
    /// not JSON is refused, and a summary row written as an array is refused.
    #[test]
    fn completed_run_reads_evidence_by_field_name() {
        let plan = plan();
        let trace = trace_of(&trace_lines());
        let summary = summary_value().to_string();
        let answers = |outcome: Result<(String, Vec<Episode>), String>| {
            outcome.map(|(_, episodes)| {
                episodes
                    .into_iter()
                    .map(|episode| (episode.answer, episode.correct))
                    .collect::<Vec<_>>()
            })
        };
        let observed = Ok(vec![("A".to_owned(), true), ("B".to_owned(), false)]);

        let annotated = trace.replacen(
            r#""status":"Completed"}"#,
            r#""status":"Completed","elapsed_ms":5}"#,
            1,
        );
        let annotated_summary = summary
            .replacen(r#""timed_out":false"#, r#""timed_out":false,"note":"x""#, 1)
            .replacen(r#""correct":true}"#, r#""correct":true,"note":"y"}"#, 1);
        assert_ne!(annotated, trace);
        assert_ne!(annotated_summary, summary);
        assert_eq!(
            answers(completed_run(&plan, &annotated, &annotated_summary)),
            observed
        );

        let positional = format!(
            "{trace}\n[1,2]\n7\n[\"task_completed\",null,null,true,\"train-t1\",\"a0\",\"Z\",\"Completed\"]"
        );
        assert_eq!(
            answers(completed_run(&plan, &positional, &summary)),
            observed
        );
        assert_eq!(
            completed_run(&plan, &format!("{trace}\nnot json"), &summary).err(),
            Some("expected ident at line 1 column 2".to_owned())
        );

        let array_row = summary.replacen(
            r#"{"id":"train-t1","assignee":"a0","answer":"A","cancelled":false,"completions":1,"correct":true}"#,
            r#"["train-t1","a0","A",false,1,true]"#,
            1,
        );
        assert_ne!(array_row, summary);
        assert_eq!(
            completed_run(&plan, &trace, &array_row).err(),
            Some("invalid type: sequence, expected a JSON object at line 1 column 105".to_owned())
        );
    }

    /// Each trace line and the summary must be JSON that a `Value` accepts,
    /// including the parts the gate does not read: a lone surrogate or a number
    /// out of range refuses the run with the parser's message, in a line that is
    /// no event, in an unread field of an event, the summary, its label or a row.
    #[test]
    fn completed_run_refuses_invalid_json_it_does_not_read() {
        let plan = plan();
        let trace = trace_of(&trace_lines());
        let summary = summary_value().to_string();
        let edit = |text: &str, field: &str, edited: &str| {
            let changed = text.replacen(field, edited, 1);
            assert_ne!(changed, text, "{field} must occur");
            changed
        };
        let completion = r#""status":"Completed"}"#;

        for (trace, summary, refusal) in [
            (
                format!("{trace}\n\"\\ud800\""),
                summary.clone(),
                "unexpected end of hex escape at line 1 column 8",
            ),
            (
                format!("{trace}\n1e400"),
                summary.clone(),
                "number out of range at line 1 column 5",
            ),
            (
                format!("{trace}\n[1e400]"),
                summary.clone(),
                "number out of range at line 1 column 6",
            ),
            (
                edit(
                    &trace,
                    completion,
                    r#""status":"Completed","note":"\ud800"}"#,
                ),
                summary.clone(),
                "unexpected end of hex escape at line 1 column 118",
            ),
            (
                edit(&trace, completion, r#""status":"Completed","note":1e400}"#),
                summary.clone(),
                "number out of range at line 1 column 115",
            ),
            (
                format!("{trace}\n{{\"event\":\"progress\",\"detail\":\"\\ud800\"}}"),
                summary.clone(),
                "unexpected end of hex escape at line 1 column 37",
            ),
            (
                trace.clone(),
                edit(
                    &summary,
                    r#""timed_out":false"#,
                    r#""timed_out":false,"note":"\ud800""#,
                ),
                "unexpected end of hex escape at line 1 column 111",
            ),
            (
                trace.clone(),
                edit(
                    &summary,
                    r#""backend":"deterministic-test"}"#,
                    r#""backend":"deterministic-test","x":1e400}"#,
                ),
                "number out of range at line 1 column 86",
            ),
            (
                trace.clone(),
                edit(
                    &summary,
                    r#""correct":true}"#,
                    r#""correct":true,"note":1e400}"#,
                ),
                "number out of range at line 1 column 212",
            ),
        ] {
            assert_eq!(
                completed_run(&plan, &trace, &summary).err(),
                Some(refusal.to_owned()),
                "trace {trace:?} summary {summary:?}"
            );
        }
    }

    fn frame(body: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(body.len() + 4);
        bytes.extend_from_slice(&u32::try_from(body.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(body);
        bytes
    }

    fn read_reply(stream: &mut UnixStream) -> Value {
        let mut length = [0u8; 4];
        stream.read_exact(&mut length).unwrap();
        let mut body = vec![0; u32::from_be_bytes(length) as usize];
        stream.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    /// One malformed request is answered with the opaque refusal, and the next
    /// connection on the same repository is still served.
    #[test]
    fn malformed_frame_is_answered_and_does_not_wedge_the_service() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        for _ in 0..2 {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client
                .write_all(&frame(b"{\"op\":\"not-an-operation\"}"))
                .unwrap();
            exchange(&mut server, &mut repository, &owner).unwrap();
            let reply = read_reply(&mut client);
            assert_eq!(reply["ok"], Value::Bool(false));
            assert_eq!(reply["error"], Value::String("unavailable".into()));
        }

        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(&frame(b"not json at all")).unwrap();
        exchange(&mut server, &mut repository, &owner).unwrap();
        assert_eq!(read_reply(&mut client)["ok"], Value::Bool(false));
        fs::remove_dir_all(root).unwrap();
    }

    /// An owner key of the wrong length is refused before any chunk is indexed,
    /// so an overlong key cannot panic the parser.
    #[test]
    fn owner_keys_of_the_wrong_length_are_refused() {
        assert!(from_hex(&"0".repeat(64)).is_some());
        assert_eq!(from_hex(&"0".repeat(63)), None);
        assert_eq!(from_hex(&"0".repeat(65)), None);
        assert_eq!(from_hex(&"0".repeat(128)), None);
        assert_eq!(from_hex(""), None);
        assert_eq!(from_hex(&"g".repeat(64)), None);
        assert_eq!(from_hex(&"A".repeat(64)), None);
        let mut expected = [0_u8; 32];
        expected[0] = 0xab;
        expected[31] = 0x0f;
        let encoded = format!("ab{}{}", "0".repeat(60), "0f");
        assert_eq!(from_hex(&encoded), Some(expected));
    }

    /// A zero length and an over-limit length are rejected before any body is
    /// read, and the connection is closed without a reply.
    #[test]
    fn invalid_frame_length_is_rejected_without_a_reply() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        for prefix in [0_u32, u32::try_from(MAX_REQUEST).unwrap() + 1, u32::MAX] {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client.write_all(&prefix.to_be_bytes()).unwrap();
            assert_eq!(
                exchange(&mut server, &mut repository, &owner).unwrap_err(),
                "invalid frame"
            );
            drop(server);
            let mut reply = Vec::new();
            assert_eq!(client.read_to_end(&mut reply).unwrap(), 0);
        }
        fs::remove_dir_all(root).unwrap();
    }

    /// A frame exactly at the request ceiling remains admissible.
    #[test]
    fn maximum_sized_frame_is_accepted() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let mut body = b"[]".to_vec();
        body.resize(MAX_REQUEST, b' ');
        let (mut client, mut server) = UnixStream::pair().unwrap();
        let service = std::thread::spawn(move || {
            exchange(&mut server, &mut repository, &owner).unwrap();
        });
        client.write_all(&frame(&body)).unwrap();
        let reply = read_reply(&mut client);
        service.join().unwrap();
        assert_eq!(reply["ok"], Value::Bool(false));
        assert_eq!(reply["error"], Value::String("unavailable".into()));
        fs::remove_dir_all(root).unwrap();
    }

    /// A public root directory is refused before any key or socket is touched.
    #[test]
    fn public_repository_root_is_refused() {
        let root = root();
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(serve(&root).unwrap_err(), "repository is not private");
        assert!(!root.join("issuer.key").exists());
        fs::remove_dir_all(root).unwrap();
    }

    /// A regular file cannot be reopened as a private repository directory.
    #[test]
    fn repository_root_must_be_a_directory() {
        let root = root();
        fs::write(&root, b"not a directory").unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(serve(&root).unwrap_err(), "repository is not private");
        fs::remove_file(root).unwrap();
    }

    /// A unrelated file at the socket path is never deleted, and a live service
    /// is never displaced.
    #[test]
    fn unrelated_or_live_socket_path_is_never_removed() {
        let root = root();
        Repository::new(&root).unwrap();
        fs::write(root.join("issuer.key"), capability().unwrap()).unwrap();
        let socket = root.join("case-memory.sock");
        fs::write(&socket, b"not a socket").unwrap();
        assert_eq!(
            serve(&root).unwrap_err(),
            "existing socket is not a stale service socket"
        );
        assert_eq!(fs::read(&socket).unwrap(), b"not a socket");
        fs::remove_file(&socket).unwrap();

        let live = UnixListener::bind(&socket).unwrap();
        assert_eq!(
            serve(&root).unwrap_err(),
            "existing socket is not a stale service socket"
        );
        assert!(socket.exists());
        assert!(UnixStream::connect(&socket).is_ok());
        drop(live);
        fs::remove_dir_all(root).unwrap();
    }

    /// An owner key that does not match, a request from another principal, and
    /// an unsupported operation are all refused without distinguishing which.
    #[test]
    fn unauthorized_and_unknown_requests_share_one_refusal() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let bodies = [
            format!(
                "{{\"op\":\"revoke\",\"owner_key\":\"{}\",\"principal\":\"a0\",\"target_uid\":\"u\",\"target_task\":\"t\"}}",
                hex(&capability().unwrap())
            ),
            "{\"op\":\"query\",\"principal\":\"a0\",\"target_uid\":\"u\",\"target_task\":\"t\",\"source_uid\":\"s\",\"source_task\":\"t\",\"epoch\":\"e\",\"capability\":\"not-hex\"}".to_owned(),
            "[]".to_owned(),
        ];
        for body in bodies {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client.write_all(&frame(body.as_bytes())).unwrap();
            exchange(&mut server, &mut repository, &owner).unwrap();
            let reply = read_reply(&mut client);
            assert_eq!(reply["ok"], Value::Bool(false));
            assert_eq!(reply["error"], Value::String("unavailable".into()));
        }
        fs::remove_dir_all(root).unwrap();
    }
    /// A creator seed schedule must be ordered and bounded; a valid one registers
    /// the generator.
    #[test]
    fn generator_schedules_must_be_ordered_and_bounded() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let artifact = root.join("artifact.bin");
        let source = root.join("source.bin");
        fs::write(&artifact, b"generator bytes").unwrap();
        fs::write(&source, b"source bytes").unwrap();
        let request = |first: u64, last: u64| {
            format!(
                "{{\"op\":\"register_generator\",\"owner_key\":\"{}\",\"artifact_path\":\"{}\",\"source_path\":\"{}\",\"seed_first\":{first},\"seed_last\":{last}}}",
                hex(&owner),
                artifact.display(),
                source.display()
            )
        };

        for (first, last) in [(10_u64, 5_u64), (0, 1_000_001)] {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client
                .write_all(&frame(request(first, last).as_bytes()))
                .unwrap();
            exchange(&mut server, &mut repository, &owner).unwrap();
            let reply = read_reply(&mut client);
            assert_eq!(reply["ok"], Value::Bool(false));
            assert_eq!(reply["error"], Value::String("unavailable".into()));
        }

        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(&frame(request(5, 10).as_bytes())).unwrap();
        exchange(&mut server, &mut repository, &owner).unwrap();
        let reply = read_reply(&mut client);
        assert_eq!(reply["ok"], Value::Bool(true));

        // The same manifest is idempotent; a wider schedule is refused.
        for (first, last, expected_ok) in [(5_u64, 10_u64, true), (5, 1_000_000, false)] {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client
                .write_all(&frame(request(first, last).as_bytes()))
                .unwrap();
            exchange(&mut server, &mut repository, &owner).unwrap();
            assert_eq!(read_reply(&mut client)["ok"], Value::Bool(expected_ok));
        }
        fs::remove_dir_all(root).unwrap();
    }

    /// A registered generator and plan accept exactly one completed run, and an
    /// empty grant list cannot authorize a cross-target read.
    #[test]
    fn a_registered_plan_accepts_one_completed_run() {
        use std::os::unix::fs::PermissionsExt;

        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let owner_key = hex(&owner);

        let generator = root.join("generator.sh");
        fs::write(
            &generator,
            "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
        )
        .unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
        let source = root.join("source.bin");
        fs::write(&source, b"source bytes").unwrap();

        let exchange_json = |repository: &mut Repository, body: String| {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client.write_all(&frame(body.as_bytes())).unwrap();
            exchange(&mut server, repository, &owner).unwrap();
            read_reply(&mut client)
        };

        let mut scenario = json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": 7,
            "agents": ["a0", "a1"],
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "question": "q1"},
                {"id": "train-t2", "assignee": "a1", "question": "q2"},
            ],
        });
        let scenario_json = scenario.to_string();

        let registered = exchange_json(
            &mut repository,
            format!(
                "{{\"op\":\"register_generator\",\"owner_key\":\"{owner_key}\",\"artifact_path\":\"{}\",\"source_path\":\"{}\",\"seed_first\":5,\"seed_last\":10}}",
                generator.display(),
                source.display()
            ),
        );
        assert_eq!(registered["ok"], Value::Bool(true));

        let planned = exchange_json(
            &mut repository,
            format!(
                "{{\"op\":\"register_plan\",\"owner_key\":\"{owner_key}\",\"scenario_json\":{},\"task_prefix\":\"train-\"}}",
                serde_json::to_string(&scenario_json).unwrap()
            ),
        );
        assert_eq!(planned["ok"], Value::Bool(true));
        let uid = planned["uid"].as_str().unwrap().to_owned();

        let trace = trace_of(&trace_lines());
        let append = |repository: &mut Repository| {
            let body = format!(
                "{{\"op\":\"append_run\",\"owner_key\":\"{owner_key}\",\"uid\":\"{uid}\",\"trace\":{},\"summary_json\":{}}}",
                serde_json::to_string(&trace).unwrap(),
                serde_json::to_string(&summary_value().to_string()).unwrap()
            );
            exchange_json(repository, body)
        };
        assert_eq!(append(&mut repository)["ok"], Value::Bool(true));
        assert_eq!(append(&mut repository)["ok"], Value::Bool(false));

        let ungranted = exchange_json(
            &mut repository,
            format!(
                "{{\"op\":\"authorize_target\",\"owner_key\":\"{owner_key}\",\"source_uid\":\"{uid}\",\"target_uid\":\"{uid}\",\"links\":[]}}"
            ),
        );
        assert_eq!(ungranted["ok"], Value::Bool(false));
        scenario["seed"] = json!(7);
        fs::remove_dir_all(root).unwrap();
    }

    /// An `authorize_target` request publishes one grant per link, valid for
    /// exactly the reviewed hour from the instant it is issued.
    #[test]
    fn issued_grants_expire_one_hour_after_issue() {
        use std::os::unix::fs::PermissionsExt;

        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let owner_key = hex(&owner);
        let generator = root.join("generator.sh");
        fs::write(
            &generator,
            "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a0\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q%s-1\"},{\"id\":\"t2\",\"assignee\":\"a0\",\"question\":\"q%s-2\"}]}' \"$6\" \"$6\" \"$6\"\n",
        )
        .unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
        let source = root.join("source.bin");
        fs::write(&source, b"source bytes").unwrap();
        let mut send = |body: String| {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client.write_all(&frame(body.as_bytes())).unwrap();
            exchange(&mut server, &mut repository, &owner).unwrap();
            read_reply(&mut client)
        };
        let registered = send(format!(
            "{{\"op\":\"register_generator\",\"owner_key\":\"{owner_key}\",\"artifact_path\":\"{}\",\"source_path\":\"{}\",\"seed_first\":5,\"seed_last\":10}}",
            generator.display(),
            source.display()
        ));
        assert_eq!(registered["ok"], Value::Bool(true));
        let plan_body = |seed: u8| {
            let scenario = json!({
                "format": "rwkv-clm-swarm-scenario",
                "name": "cooperative-2",
                "seed": seed,
                "agents": ["a0", "a0"],
                "tasks": [
                    {"id": "train-t1", "assignee": "a0", "question": format!("q{seed}-1")},
                    {"id": "train-t2", "assignee": "a0", "question": format!("q{seed}-2")},
                ],
            })
            .to_string();
            format!(
                "{{\"op\":\"register_plan\",\"owner_key\":\"{owner_key}\",\"scenario_json\":{},\"task_prefix\":\"train-\"}}",
                serde_json::to_string(&scenario).unwrap()
            )
        };
        let planned = send(plan_body(7));
        assert_eq!(planned["ok"], Value::Bool(true));
        let source_uid = planned["uid"].as_str().unwrap().to_owned();
        let mut lines = trace_lines();
        lines[2]["agent"] = json!("a0");
        lines[4]["agent"] = json!("a0");
        let mut summary = summary_value();
        summary["tasks"][1]["assignee"] = json!("a0");
        let appended = send(format!(
            "{{\"op\":\"append_run\",\"owner_key\":\"{owner_key}\",\"uid\":\"{source_uid}\",\"trace\":{},\"summary_json\":{}}}",
            serde_json::to_string(&trace_of(&lines)).unwrap(),
            serde_json::to_string(&summary.to_string()).unwrap()
        ));
        assert_eq!(appended["ok"], Value::Bool(true));
        let planned = send(plan_body(8));
        assert_eq!(planned["ok"], Value::Bool(true));
        let target_uid = planned["uid"].as_str().unwrap().to_owned();

        let before = now_s().unwrap();
        let granted = send(format!(
            "{{\"op\":\"authorize_target\",\"owner_key\":\"{owner_key}\",\"source_uid\":\"{source_uid}\",\"target_uid\":\"{target_uid}\",\"links\":[{{\"source_task\":\"train-t1\",\"target_task\":\"train-t2\"}}]}}"
        ));
        let after = now_s().unwrap();
        assert_eq!(granted["ok"], Value::Bool(true));
        assert_eq!(granted["capabilities"].as_array().map(Vec::len), Some(1));
        let [grant] = repository.active.grants.as_slice() else {
            panic!("exactly one grant must be published");
        };
        assert_eq!(grant.principal, "a0");
        assert!(
            (before + 3600..=after + 3600).contains(&grant.valid_until),
            "grant valid until {} issued between {before} and {after}",
            grant.valid_until
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// The service binds its socket owner-only and answers a real peer over it.
    #[test]
    fn serve_binds_a_private_socket_and_answers_a_peer() {
        let root = root();
        let served = {
            let root = root.clone();
            std::thread::spawn(move || {
                let _ = serve(&root);
            })
        };
        let socket = root.join("case-memory.sock");
        let mut ready = false;
        for _ in 0..600 {
            if fs::metadata(&socket)
                .map(|metadata| metadata.permissions().mode() & 0o777 == 0o600)
                .unwrap_or(false)
            {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(ready, "service socket must appear owner-only");

        for _ in 0..2 {
            let mut client = UnixStream::connect(&socket).unwrap();
            client
                .write_all(&frame(b"{\"op\":\"not-an-operation\"}"))
                .unwrap();
            let reply = read_reply(&mut client);
            assert_eq!(reply["ok"], Value::Bool(false));
            assert_eq!(reply["error"], Value::String("unavailable".into()));
        }
        drop(served);
        fs::remove_dir_all(root).unwrap();
    }

    /// A first start that fails before its key and repository are both in place
    /// leaves no root that later starts cannot serve: the next start creates the
    /// repository and answers a peer. The failing start is a child process whose
    /// RLIMIT_FSIZE refuses a write: at 0 bytes the key's, at 32 bytes (the key
    /// fits) the first epoch's.
    #[test]
    fn a_first_start_that_fails_does_not_strand_its_root() {
        const CHILD: &str = "CASE_SERVICE_FAILING_START_CHILD";
        const LIMIT: &str = "CASE_SERVICE_FAILING_START_LIMIT";
        if let (Some(path), Some(limit)) = (std::env::var_os(CHILD), std::env::var(LIMIT).ok()) {
            use rustix::process::{Resource, Rlimit};

            let maximum = rustix::process::getrlimit(Resource::Fsize).maximum;
            rustix::process::setrlimit(
                Resource::Fsize,
                Rlimit {
                    current: Some(limit.parse().unwrap()),
                    maximum,
                },
            )
            .unwrap();
            assert_eq!(
                serve(Path::new(&path)),
                Err("File too large (os error 27)".to_owned())
            );
            return;
        }

        for limit in ["0", "32"] {
            let root = root();
            // Ignore SIGXFSZ so the refused write returns EFBIG instead of
            // killing the child, and read its report through pipes, which the
            // limit spares.
            let child = std::process::Command::new("sh")
                .arg("-c")
                .arg("trap '' XFSZ; exec \"$@\"")
                .arg("sh")
                .arg(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "repository::ipc::tests::a_first_start_that_fails_does_not_strand_its_root",
                    "--nocapture",
                ])
                .env(CHILD, &root)
                .env(LIMIT, limit)
                .output()
                .unwrap();
            assert!(
                child.status.success(),
                "the start limited to {limit} bytes must report its refused write: {}{}",
                String::from_utf8_lossy(&child.stdout),
                String::from_utf8_lossy(&child.stderr)
            );

            let (sender, receiver) = std::sync::mpsc::channel();
            let served = {
                let root = root.clone();
                std::thread::spawn(move || {
                    let _ = sender.send(serve(&root));
                })
            };
            let socket = root.join("case-memory.sock");
            let started = (0..600).find_map(|_| {
                if let Ok(returned) = receiver.try_recv() {
                    return Some(Err(returned));
                }
                if fs::metadata(&socket)
                    .is_ok_and(|metadata| metadata.permissions().mode() & 0o777 == 0o600)
                {
                    return Some(Ok(()));
                }
                std::thread::sleep(Duration::from_millis(5));
                None
            });
            assert_eq!(
                started,
                Some(Ok(())),
                "after a start limited to {limit} bytes"
            );
            let mut client = UnixStream::connect(&socket).unwrap();
            client
                .write_all(&frame(b"{\"op\":\"not-an-operation\"}"))
                .unwrap();
            assert_eq!(
                read_reply(&mut client)["error"],
                Value::String("unavailable".into())
            );
            assert_eq!(fs::read(root.join("issuer.key")).unwrap().len(), 32);
            drop(served);
            fs::remove_dir_all(root).unwrap();
        }
    }
    /// A frame of exactly the declared maximum is accepted, and trailing
    /// whitespace after the JSON body does not change that.
    #[test]
    fn frame_at_the_declared_maximum_is_accepted() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let mut body = br#"{"op":"not-an-operation"}"#.to_vec();
        body.resize(MAX_REQUEST, b' ');
        assert_eq!(body.len(), MAX_REQUEST);

        let (mut client, mut server) = UnixStream::pair().unwrap();
        // The frame cannot fit in the socket buffer, so the writer must run
        // while the reader consumes it.
        let writer = std::thread::spawn(move || {
            client.write_all(&frame(&body)).unwrap();
            client
        });
        exchange(&mut server, &mut repository, &owner).unwrap();
        let mut client = writer.join().unwrap();
        assert_eq!(read_reply(&mut client)["ok"], Value::Bool(false));
        fs::remove_dir_all(root).unwrap();
    }

    /// A registered plan must be exactly the pinned generator's canonical output:
    /// an extra scenario field, three tasks, or a renamed task is refused.
    #[test]
    fn registered_plans_must_match_the_pinned_generator_output() {
        use std::os::unix::fs::PermissionsExt;

        let two_tasks = "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n";
        let three_tasks = "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"},{\"id\":\"t3\",\"assignee\":\"a0\",\"question\":\"q3\"}]}' \"$6\"\n";
        let renamed_task = "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"x1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n";

        let admits_raw = |script: &str, scenario_json: &str| {
            let root = root();
            let mut repository = Repository::new(&root).unwrap();
            let owner = capability().unwrap();
            let owner_key = hex(&owner);
            let generator = root.join("generator.sh");
            fs::write(&generator, script).unwrap();
            fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
            let source = root.join("source.bin");
            fs::write(&source, b"source bytes").unwrap();
            let exchange_json = |repository: &mut Repository, body: String| {
                let (mut client, mut server) = UnixStream::pair().unwrap();
                client.write_all(&frame(body.as_bytes())).unwrap();
                exchange(&mut server, repository, &owner).unwrap();
                read_reply(&mut client)
            };
            let registered = exchange_json(
                &mut repository,
                format!(
                    "{{\"op\":\"register_generator\",\"owner_key\":\"{owner_key}\",\"artifact_path\":\"{}\",\"source_path\":\"{}\",\"seed_first\":5,\"seed_last\":10}}",
                    generator.display(),
                    source.display()
                ),
            );
            assert_eq!(registered["ok"], Value::Bool(true));
            let planned = exchange_json(
                &mut repository,
                format!(
                    "{{\"op\":\"register_plan\",\"owner_key\":\"{owner_key}\",\"scenario_json\":{},\"task_prefix\":\"train-\"}}",
                    serde_json::to_string(scenario_json).unwrap()
                ),
            );
            let admitted = planned["ok"] == Value::Bool(true);
            fs::remove_dir_all(root).unwrap();
            admitted
        };

        let admits = |script: &str, scenario: &Value| admits_raw(script, &scenario.to_string());
        let scenario = |tasks: Value, extra: bool| {
            let mut value = json!({
                "format": "rwkv-clm-swarm-scenario",
                "name": "cooperative-2",
                "seed": 7,
                "agents": ["a0", "a1"],
                "tasks": tasks,
            });
            if extra {
                value["note"] = json!("unexpected");
            }
            value
        };
        let canonical = || {
            scenario(
                json!([
                    {"id": "train-t1", "assignee": "a0", "question": "q1"},
                    {"id": "train-t2", "assignee": "a1", "question": "q2"},
                ]),
                false,
            )
        };

        assert!(admits(two_tasks, &canonical()));
        assert!(!admits_raw(
            two_tasks,
            &serde_json::to_string_pretty(&canonical()).unwrap()
        ));
        assert!(!admits(
            two_tasks,
            &scenario(canonical()["tasks"].clone(), true)
        ));
        assert!(!admits(
            three_tasks,
            &scenario(
                json!([
                    {"id": "train-t1", "assignee": "a0", "question": "q1"},
                    {"id": "train-t2", "assignee": "a1", "question": "q2"},
                    {"id": "train-t3", "assignee": "a0", "question": "q3"},
                ]),
                false,
            ),
        ));
        assert!(!admits(
            renamed_task,
            &scenario(
                json!([
                    {"id": "train-x1", "assignee": "a0", "question": "q1"},
                    {"id": "train-t2", "assignee": "a1", "question": "q2"},
                ]),
                false,
            ),
        ));
    }

    /// Registration checks the owner key before reading any path: a complete,
    /// valid registration body under a foreign key leaves the repository empty.
    #[test]
    fn generator_registration_requires_the_owner_key() {
        use std::os::unix::fs::PermissionsExt;

        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let generator = root.join("generator.sh");
        fs::write(
            &generator,
            "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
        )
        .unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
        let source = root.join("source.bin");
        fs::write(&source, b"source bytes").unwrap();

        let foreign = hex(&capability().unwrap());
        let body = format!(
            "{{\"op\":\"register_generator\",\"owner_key\":\"{foreign}\",\"artifact_path\":\"{}\",\"source_path\":\"{}\",\"seed_first\":5,\"seed_last\":10}}",
            generator.display(),
            source.display()
        );
        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(&frame(body.as_bytes())).unwrap();
        exchange(&mut server, &mut repository, &owner).unwrap();
        assert_eq!(read_reply(&mut client)["ok"], Value::Bool(false));
        assert!(repository.active.generator.is_none());
        fs::remove_dir_all(root).unwrap();
    }

    /// Plan registration and run append also check the owner key before mutating:
    /// a foreign key on a complete request leaves the epoch untouched.
    #[test]
    fn plan_and_run_mutations_require_the_owner_key() {
        use std::os::unix::fs::PermissionsExt;

        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let generator = root.join("generator.sh");
        fs::write(
            &generator,
            "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
        )
        .unwrap();
        fs::set_permissions(&generator, fs::Permissions::from_mode(0o700)).unwrap();
        let source = root.join("source.bin");
        fs::write(&source, b"source bytes").unwrap();
        repository
            .register_generator(&generator, &source, 5, 10)
            .unwrap();

        let scenario = json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": 7,
            "agents": ["a0", "a1"],
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "question": "q1"},
                {"id": "train-t2", "assignee": "a1", "question": "q2"},
            ],
        })
        .to_string();
        let foreign = hex(&capability().unwrap());
        let exchange_json = |repository: &mut Repository, body: String| {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            client.write_all(&frame(body.as_bytes())).unwrap();
            exchange(&mut server, repository, &owner).unwrap();
            read_reply(&mut client)
        };

        let plan = exchange_json(
            &mut repository,
            format!(
                "{{\"op\":\"register_plan\",\"owner_key\":\"{foreign}\",\"scenario_json\":{},\"task_prefix\":\"train-\"}}",
                serde_json::to_string(&scenario).unwrap()
            ),
        );
        assert_eq!(plan["ok"], Value::Bool(false));
        assert!(repository.active.plans.is_empty());

        let uid = repository.register_plan(&scenario, "train-").unwrap().0;
        let trace = trace_of(&trace_lines());
        let run = exchange_json(
            &mut repository,
            format!(
                "{{\"op\":\"append_run\",\"owner_key\":\"{foreign}\",\"uid\":\"{uid}\",\"trace\":{},\"summary_json\":{}}}",
                serde_json::to_string(&trace).unwrap(),
                serde_json::to_string(&summary_value().to_string()).unwrap()
            ),
        );
        assert_eq!(run["ok"], Value::Bool(false));
        assert!(repository.active.runs.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    // A valid query must return its source episode and source UID.
    #[test]
    fn handle_returns_a_successful_query_response() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let mut epoch = repository.active.clone();
        epoch.parent = Some(repository.active_id().to_owned());
        epoch.plans = vec![
            Plan {
                uid: "source".into(),
                generator_manifest_blake3: hash(b"manifest"),
                scenario_blake3: hash(b"source scenario"),
                seed: 7,
                generated_at_ns: 10,
                assignments: vec![Assignment {
                    task: "source-task".into(),
                    assignee: "a0".into(),
                    question_blake3: hash(b"source question"),
                }],
            },
            Plan {
                uid: "target".into(),
                generator_manifest_blake3: hash(b"manifest"),
                scenario_blake3: hash(b"target scenario"),
                seed: 8,
                generated_at_ns: 30,
                assignments: vec![Assignment {
                    task: "target-task".into(),
                    assignee: "a0".into(),
                    question_blake3: hash(b"target question"),
                }],
            },
        ];
        epoch.runs = vec![crate::repository::SourceRun {
            uid: "source".into(),
            trace_blake3: hash(b"observed trace"),
            completed_at_ns: 20,
            episodes: vec![Episode {
                task: "source-task".into(),
                agent: "a0".into(),
                answer: "observed source answer".into(),
                correct: true,
            }],
        }];
        repository.publish(epoch).unwrap();
        let secret = capability().unwrap();
        repository
            .authorize_target(vec![Grant {
                principal: "a0".into(),
                source_uid: "source".into(),
                source_task: "source-task".into(),
                target_uid: "target".into(),
                target_task: "target-task".into(),
                capability_blake3: hash(&secret),
                valid_until: i64::MAX,
            }])
            .unwrap();
        let epoch_id = repository.active_id().to_owned();
        let response = handle(
            &mut repository,
            &owner,
            Request::Query {
                principal: "a0".into(),
                target_uid: "target".into(),
                target_task: "target-task".into(),
                source_uid: "source".into(),
                source_task: "source-task".into(),
                epoch: epoch_id,
                capability: hex(&secret),
            },
        )
        .unwrap();

        assert!(response.ok);
        assert_eq!(response.episode.unwrap().answer, "observed source answer");
        assert_eq!(response.source_uid.as_deref(), Some("source"));
        assert!(response.receipt.is_some());
        fs::remove_dir_all(root).unwrap();
    }

    // A short frame-length prefix must be reported as a truncated frame.
    #[test]
    fn exchange_rejects_a_truncated_frame_length() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(&[0, 0]).unwrap();
        client.shutdown(Shutdown::Write).unwrap();

        assert_eq!(
            exchange(&mut server, &mut repository, &owner).unwrap_err(),
            "failed to fill whole buffer"
        );
        fs::remove_dir_all(root).unwrap();
    }

    // A short request body must not be turned into an opaque malformed request.
    #[test]
    fn exchange_rejects_a_truncated_frame_body() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(&2u32.to_be_bytes()).unwrap();
        client.write_all(b"{").unwrap();
        client.shutdown(Shutdown::Write).unwrap();

        assert_eq!(
            exchange(&mut server, &mut repository, &owner).unwrap_err(),
            "failed to fill whole buffer"
        );
        fs::remove_dir_all(root).unwrap();
    }

    /// A request must arrive whole within one deadline. A peer that sends its
    /// body a byte every two seconds, so that no single read waits five seconds,
    /// is cut off when the deadline passes, without a reply, instead of holding
    /// the service until its last byte; a body that is complete after two
    /// seconds is still answered.
    #[test]
    fn a_trickled_request_is_cut_off_at_its_deadline() {
        let root = root();
        let mut repository = Repository::new(&root).unwrap();
        let owner = capability().unwrap();
        let mut trickle = |body: &'static [u8], gap: Duration| {
            let (mut client, mut server) = UnixStream::pair().unwrap();
            let peer = std::thread::spawn(move || {
                client
                    .write_all(&u32::try_from(body.len()).unwrap().to_be_bytes())
                    .unwrap();
                for byte in body {
                    std::thread::sleep(gap);
                    if client.write_all(&[*byte]).is_err() {
                        break;
                    }
                }
                let mut reply = Vec::new();
                let _ = client.read_to_end(&mut reply);
                reply
            });
            let outcome = exchange(&mut server, &mut repository, &owner);
            drop(server);
            (outcome, peer.join().unwrap())
        };

        let (outcome, reply) = trickle(b"[]", Duration::from_secs(1));
        assert_eq!(outcome, Ok(()));
        assert_eq!(&reply[4..], br#"{"ok":false,"error":"unavailable"}"#);
        assert_eq!(
            trickle(b"[]  ", Duration::from_secs(2)),
            (
                Err("Resource temporarily unavailable (os error 11)".to_owned()),
                Vec::new()
            )
        );
        fs::remove_dir_all(root).unwrap();
    }

    // A stale socket that cannot be unlinked must preserve the unlink error.
    #[test]
    fn serve_returns_stale_socket_removal_errors() {
        const CHILD: &str = "CASE_SERVICE_STALE_SOCKET_CHILD";
        if let Some(path) = std::env::var_os(CHILD) {
            drop(UnixListener::bind(path).unwrap());
            return;
        }

        let root = root();
        Repository::new(&root).unwrap();
        fs::write(root.join("issuer.key"), capability().unwrap()).unwrap();
        let socket = root.join("case-memory.sock");
        // Bind the soon-stale socket in a child process: a listener bound here
        // could be inherited by another test's concurrent fork and look live.
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "repository::ipc::tests::serve_returns_stale_socket_removal_errors",
            ])
            .env(CHILD, &socket)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "socket-binding child failed: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        assert!(
            fs::symlink_metadata(&socket)
                .unwrap()
                .file_type()
                .is_socket()
        );
        assert!(UnixStream::connect(&socket).is_err());
        fs::set_permissions(&root, fs::Permissions::from_mode(0o500)).unwrap();
        let expected = fs::remove_file(&socket).unwrap_err().to_string();

        assert_eq!(serve(&root), Err(expected));
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
