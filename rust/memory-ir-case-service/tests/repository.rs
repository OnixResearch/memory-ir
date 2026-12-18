use std::path::PathBuf;

use neural_stream_memory_ir_case_service::repository::{Repository, SourceId};

/// One private temporary root, removed on drop.
struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("case-repository-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Self(root)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Revoking a grant that was never issued is refused instead of publishing an
/// unchanged epoch, and an empty grant list never authorizes a target.
#[test]
fn absent_grants_cannot_be_revoked_or_authorized() {
    let root = TempRoot::new("grants");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let active = repository.active_id().to_owned();

    assert_eq!(
        repository.revoke("principal", "train-1", "train-t1"),
        Err("no such current grant".to_owned())
    );
    assert_eq!(
        repository.authorize_target(Vec::new()),
        Err("no explicit cross-target grants".to_owned())
    );
    assert_eq!(repository.active_id(), active);
}

/// Withdrawing or superseding a source that was never completed is refused.
#[test]
fn unknown_sources_cannot_be_withdrawn_or_superseded() {
    let root = TempRoot::new("sources");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let active = repository.active_id().to_owned();
    let unknown = SourceId {
        uid: "train-unknown".to_owned(),
        task: "t1".to_owned(),
    };

    assert_eq!(
        repository.retract("train-unknown", "t1"),
        Err("unknown or withdrawn source".to_owned())
    );
    assert_eq!(
        repository.supersede(unknown.clone(), unknown),
        Err("unknown or already withdrawn predecessor".to_owned())
    );
    assert_eq!(repository.active_id(), active);
}

/// Withdrawing an already withdrawn completed source is refused without rotating the epoch.
#[test]
fn a_completed_source_cannot_be_withdrawn_twice() {
    let root = TempRoot::new("withdraw-twice");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let uid = registered_plan(&mut repository, &root.0);
    repository
        .append_run(
            &uid,
            &"ab".repeat(32),
            vec![
                episode("train-t1", "a0", "one"),
                episode("train-t2", "a1", "two"),
            ],
        )
        .expect("registered run must append");
    repository
        .retract(&uid, "train-t1")
        .expect("first withdrawal must publish");
    let epoch = repository.active_id().to_owned();
    assert_eq!(
        repository.retract(&uid, "train-t1"),
        Err("unknown or withdrawn source".into())
    );
    assert_eq!(repository.active_id(), epoch);
}

/// Register one shell generator and one plan, returning the minted UID.
fn registered_plan(repository: &mut Repository, root: &std::path::Path) -> String {
    use std::os::unix::fs::PermissionsExt;

    let generator = root.join("generator.sh");
    std::fs::write(
        &generator,
        "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
    )
    .expect("generator must write");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = serde_json::json!({
        "format": "rwkv-clm-swarm-scenario",
        "name": "cooperative-2",
        "seed": 7,
        "agents": ["a0", "a1"],
        "tasks": [
            {"id": "train-t1", "assignee": "a0", "question": "q1"},
            {"id": "train-t2", "assignee": "a1", "question": "q2"},
        ],
    });
    repository
        .register_plan(&scenario.to_string(), "train-")
        .expect("plan must register")
        .0
}

fn episode(
    task: &str,
    agent: &str,
    answer: &str,
) -> neural_stream_memory_ir_case_service::repository::Episode {
    neural_stream_memory_ir_case_service::repository::Episode {
        task: task.to_owned(),
        agent: agent.to_owned(),
        answer: answer.to_owned(),
        correct: true,
    }
}

/// A run is accepted once, only with a hash-shaped trace and exactly the plan's
/// assignments, each completed by its registered agent with a bounded answer.
#[test]
fn append_run_requires_a_fresh_complete_matching_observation() {
    let root = TempRoot::new("runs");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let uid = registered_plan(&mut repository, &root.0);
    let trace = "ab".repeat(32);
    let complete = vec![
        episode("train-t1", "a0", "one"),
        episode("train-t2", "a1", "two"),
    ];

    for (trace_blake3, episodes, expected) in [
        (
            "not-a-hash".to_owned(),
            complete.clone(),
            "source run is not a fresh, complete registered plan",
        ),
        (
            trace.clone(),
            vec![complete[0].clone()],
            "source run is not a fresh, complete registered plan",
        ),
        (
            trace.clone(),
            vec![
                episode("train-t1", "a0", "one"),
                episode("train-t1", "a1", "two"),
            ],
            "source outcome differs from its registered assignment",
        ),
        (
            trace.clone(),
            vec![
                episode("train-t1", "a0", ""),
                episode("train-t2", "a1", "two"),
            ],
            "source outcome differs from its registered assignment",
        ),
        (
            trace.clone(),
            vec![
                episode("train-t1", "a0", "one"),
                episode("train-t2", "a0", "two"),
            ],
            "source outcome differs from its registered assignment",
        ),
    ] {
        assert_eq!(
            repository.append_run(&uid, &trace_blake3, episodes),
            Err(expected.to_owned())
        );
    }
    assert!(repository.append_run(&uid, &trace, complete).is_ok());
    assert_eq!(
        repository.append_run(&uid, &trace, vec![]),
        Err("source run is not a fresh, complete registered plan".to_owned())
    );
}

/// A run's trace digest is 64 lower-case hex digits and never the all-zero value,
/// which stands for an absent identity; a digest with leading zeros is still one.
#[test]
fn a_trace_digest_must_be_lower_case_and_present() {
    let root = TempRoot::new("trace-digest");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let uid = registered_plan(&mut repository, &root.0);
    let complete = || {
        vec![
            episode("train-t1", "a0", "one"),
            episode("train-t2", "a1", "two"),
        ]
    };
    let active = repository.active_id().to_owned();

    for trace_blake3 in [
        "0".repeat(64),
        "AB".repeat(32),
        format!("{}A", "a".repeat(63)),
    ] {
        assert_eq!(
            repository.append_run(&uid, &trace_blake3, complete()),
            Err("source run is not a fresh, complete registered plan".to_owned()),
            "trace digest {trace_blake3}"
        );
    }
    assert_eq!(repository.active_id(), active);
    assert!(
        repository
            .append_run(&uid, &format!("{}1", "0".repeat(63)), complete())
            .is_ok()
    );
}

/// Register a seed-varying generator and two plans: the first completed before the
/// second is generated, so a grant from the first to the second is admissible.
fn two_plans(repository: &mut Repository, root: &std::path::Path) -> (String, String, String) {
    use std::os::unix::fs::PermissionsExt;

    let generator = root.join("generator.sh");
    std::fs::write(
        &generator,
        "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a0\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q%s-1\"},{\"id\":\"t2\",\"assignee\":\"a0\",\"question\":\"q%s-2\"}]}' \"$6\" \"$6\" \"$6\"\n",
    )
    .expect("generator must write");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = |seed: u8| {
        serde_json::json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": seed,
            "agents": ["a0", "a0"],
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "question": format!("q{seed}-1")},
                {"id": "train-t2", "assignee": "a0", "question": format!("q{seed}-2")},
            ],
        })
        .to_string()
    };
    let (first, _) = repository
        .register_plan(&scenario(7), "train-")
        .expect("first plan must register");
    repository
        .append_run(
            &first,
            &"ab".repeat(32),
            vec![
                episode("train-t1", "a0", "one"),
                episode("train-t2", "a0", "two"),
            ],
        )
        .expect("first run must append");
    let (second, _) = repository
        .register_plan(&scenario(8), "train-")
        .expect("second plan must register");
    (first, second, "cd".repeat(32))
}

/// A grant must be new, unexpired, hash-bound, and disjoint from its source; only
/// then is the exact source-to-target relation published.
#[test]
fn grants_require_a_new_disjoint_hash_bound_target() {
    let root = TempRoot::new("authorize");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source_uid, target_uid, capability) = two_plans(&mut repository, &root.0);
    let grant = |capability: String, valid_until: i64| {
        neural_stream_memory_ir_case_service::repository::Grant {
            principal: "a0".to_owned(),
            target_uid: target_uid.clone(),
            target_task: "train-t2".to_owned(),
            source_uid: source_uid.clone(),
            source_task: "train-t1".to_owned(),
            capability_blake3: capability,
            valid_until,
        }
    };
    let refusal = "grant is not a new disjoint and prior source-to-target assignment";

    assert_eq!(
        repository.authorize_target(vec![grant("not-a-hash".to_owned(), i64::MAX)]),
        Err(refusal.to_owned())
    );
    let mut wrong_principal = grant(capability.clone(), i64::MAX);
    wrong_principal.principal = "a1".to_owned();
    assert_eq!(
        repository.authorize_target(vec![wrong_principal]),
        Err(refusal.to_owned())
    );
    assert_eq!(
        repository.authorize_target(vec![grant(capability.clone(), 1)]),
        Err(refusal.to_owned())
    );
    assert!(
        repository
            .authorize_target(vec![grant(capability.clone(), i64::MAX)])
            .is_ok()
    );
    assert_eq!(
        repository.authorize_target(vec![grant(capability, i64::MAX)]),
        Err(refusal.to_owned())
    );
}

/// A grant's capability digest is 64 lower-case hex digits and never the all-zero
/// absent value. A query only ever presents a lower-case digest, so a grant under
/// any other spelling could never be redeemed, yet it would hold the target
/// assignment against a correct grant.
#[test]
fn a_capability_digest_must_be_lower_case_and_present() {
    let root = TempRoot::new("capability-digest");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source_uid, target_uid, _) = two_plans(&mut repository, &root.0);
    let grant =
        |capability_blake3: String| neural_stream_memory_ir_case_service::repository::Grant {
            principal: "a0".to_owned(),
            target_uid: target_uid.clone(),
            target_task: "train-t2".to_owned(),
            source_uid: source_uid.clone(),
            source_task: "train-t1".to_owned(),
            capability_blake3,
            valid_until: i64::MAX,
        };
    let active = repository.active_id().to_owned();

    for capability_blake3 in [
        "0".repeat(64),
        "CD".repeat(32),
        format!("{}C", "c".repeat(63)),
    ] {
        assert_eq!(
            repository.authorize_target(vec![grant(capability_blake3.clone())]),
            Err("grant is not a new disjoint and prior source-to-target assignment".to_owned()),
            "capability digest {capability_blake3}"
        );
    }
    assert_eq!(repository.active_id(), active);
    let secret = [0x5a_u8; 32];
    let epoch = repository
        .authorize_target(vec![grant(blake3::hash(&secret).to_hex().to_string())])
        .expect("a lower-case digest must publish");
    assert_eq!(
        repository
            .query(
                "a0",
                (&target_uid, "train-t2"),
                (&source_uid, "train-t1"),
                &epoch,
                &secret
            )
            .map(|(episode, _)| episode.answer),
        Ok("one".to_owned())
    );
}

/// A grant's principal must be the assignee of both the source and the target
/// assignment; each half is checked independently.
#[test]
fn grants_bind_the_principal_on_both_sides() {
    let root = TempRoot::new("principal");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    use std::os::unix::fs::PermissionsExt;
    let generator = root.0.join("generator.sh");
    std::fs::write(
        &generator,
        "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q%s-1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q%s-2\"}]}' \"$6\" \"$6\" \"$6\"\n",
    )
    .expect("generator must write");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = |seed: u8| {
        serde_json::json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": seed,
            "agents": ["a0", "a1"],
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "question": format!("q{seed}-1")},
                {"id": "train-t2", "assignee": "a1", "question": format!("q{seed}-2")},
            ],
        })
        .to_string()
    };
    let (first, _) = repository
        .register_plan(&scenario(7), "train-")
        .expect("first plan must register");
    repository
        .append_run(
            &first,
            &"ab".repeat(32),
            vec![
                episode("train-t1", "a0", "one"),
                episode("train-t2", "a1", "two"),
            ],
        )
        .expect("first run must append");
    let (second, _) = repository
        .register_plan(&scenario(8), "train-")
        .expect("second plan must register");
    let grant = |principal: &str| neural_stream_memory_ir_case_service::repository::Grant {
        principal: principal.to_owned(),
        target_uid: second.clone(),
        target_task: "train-t2".to_owned(),
        source_uid: first.clone(),
        source_task: "train-t1".to_owned(),
        capability_blake3: "cd".repeat(32),
        valid_until: i64::MAX,
    };
    let refusal = "grant is not a new disjoint and prior source-to-target assignment";
    // Source assignee is a0, target assignee is a1: neither principal satisfies both.
    assert_eq!(
        repository.authorize_target(vec![grant("a1")]),
        Err(refusal.to_owned())
    );
    assert_eq!(
        repository.authorize_target(vec![grant("a0")]),
        Err(refusal.to_owned())
    );
}

/// A previously withdrawn source cannot be presented as a supersession predecessor.
#[test]
fn withdrawn_sources_cannot_be_superseded() {
    let root = TempRoot::new("supersede-withdrawn");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source, replacement, _) = two_plans(&mut repository, &root.0);
    repository
        .retract(&source, "train-t1")
        .expect("completed source must withdraw");
    let epoch = repository.active_id().to_owned();
    assert_eq!(
        repository.supersede(
            SourceId {
                uid: source,
                task: "train-t1".to_owned(),
            },
            SourceId {
                uid: replacement,
                task: "train-t1".to_owned(),
            }
        ),
        Err("unknown or already withdrawn predecessor".to_owned())
    );
    assert_eq!(repository.active_id(), epoch);
}

/// A query needs the exact capability bytes, the current grant, and a source that
/// has not been withdrawn; a valid read returns the observed answer and a receipt.
#[test]
fn queries_need_the_exact_capability_and_an_unwithdrawn_source() {
    let root = TempRoot::new("query");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source_uid, target_uid, _capability_hex) = two_plans(&mut repository, &root.0);
    let capability = vec![0xcd_u8; 32];
    repository
        .authorize_target(vec![
            neural_stream_memory_ir_case_service::repository::Grant {
                principal: "a0".to_owned(),
                target_uid: target_uid.clone(),
                target_task: "train-t2".to_owned(),
                source_uid: source_uid.clone(),
                source_task: "train-t1".to_owned(),
                capability_blake3: blake3::hash(&capability).to_hex().to_string(),
                valid_until: i64::MAX,
            },
        ])
        .expect("grant must publish");
    let epoch = repository.active_id().to_owned();
    let read = |repository: &mut Repository,
                epoch: &str,
                capability: &[u8]|
     -> Result<
        (
            neural_stream_memory_ir_case_service::repository::Episode,
            String,
        ),
        String,
    > {
        repository.query(
            "a0",
            (&target_uid, "train-t2"),
            (&source_uid, "train-t1"),
            epoch,
            capability,
        )
    };

    let (episode, receipt) = read(&mut repository, &epoch, &capability).expect("read must succeed");
    assert_eq!(episode.answer, "one");
    assert_eq!(receipt.len(), 64);
    assert!(receipt.bytes().all(|byte| byte.is_ascii_hexdigit()));

    assert!(read(&mut repository, &epoch, &[0xcd_u8; 31]).is_err());
    assert!(read(&mut repository, &epoch, &[0xce_u8; 32]).is_err());

    repository
        .retract(&source_uid, "train-t1")
        .expect("retraction must publish");
    assert!(read(&mut repository, &epoch, &capability).is_err());
}

/// Reopening only accepts a hash-shaped active pointer naming an epoch file whose
/// bytes hash to that name and declare the recognized schema.
#[test]
fn open_rejects_invalid_pointers_and_epoch_content() {
    let root = TempRoot::new("epoch-read");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let active = root.0.join("active");
    let epochs = root.0.join("epochs");
    let reason = |result: Result<Repository, String>| result.err();
    let initial = std::fs::read_to_string(&active).expect("pointer must read");
    let initial_bytes = std::fs::read(epochs.join(&initial)).expect("epoch must read");

    // A stored epoch one byte over one MiB is refused even though the file is named
    // by its own content hash; `epoch_and_answer_byte_boundaries_are_enforced`
    // reopens an epoch of exactly one MiB.
    let mut oversized = initial_bytes;
    oversized.resize(1024 * 1024 + 1, b' ');
    let id = blake3::hash(&oversized).to_hex().to_string();
    std::fs::write(epochs.join(&id), &oversized).expect("epoch must write");
    std::fs::remove_file(&active).expect("pointer must replace");
    std::fs::write(&active, &id).expect("pointer must write");
    assert_eq!(
        reason(Repository::open(&root.0)),
        Some("epoch content differs".to_owned())
    );

    std::fs::remove_file(&active).expect("pointer must replace");
    std::fs::write(&active, "not-a-hash").expect("pointer must write");
    assert_eq!(
        reason(Repository::open(&root.0)),
        Some("invalid epoch pointer".to_owned())
    );
    // A hash is exactly 64 hexadecimal digits: neither length nor alphabet alone.
    // It is lower-case, as epochs are named, and never the all-zero absent value.
    for pointer in [
        "zz".repeat(32),
        "ab".to_owned(),
        initial.to_ascii_uppercase(),
        "0".repeat(64),
    ] {
        std::fs::remove_file(&active).expect("pointer must replace");
        std::fs::write(&active, &pointer).expect("pointer must write");
        assert_eq!(
            reason(Repository::open(&root.0)),
            Some("invalid epoch pointer".to_owned()),
            "pointer {pointer:?}"
        );
    }

    let absent = "ab".repeat(32);
    std::fs::remove_file(&active).expect("pointer must replace");
    std::fs::write(&active, &absent).expect("pointer must write");
    assert!(reason(Repository::open(&root.0)).is_some());

    std::fs::write(epochs.join(&absent), b"not an epoch").expect("epoch must write");
    assert_eq!(
        reason(Repository::open(&root.0)),
        Some("epoch content differs".to_owned())
    );

    let foreign_schema = br#"{"schema":"other.v0","parent":null,"generator":null,"plans":[],"runs":[],"grants":[],"withdrawn":[],"successors":[]}"#;
    let id = blake3::hash(foreign_schema).to_hex().to_string();
    std::fs::write(epochs.join(&id), foreign_schema).expect("epoch must write");
    std::fs::remove_file(&active).expect("pointer must replace");
    std::fs::write(&active, &id).expect("pointer must write");
    assert_eq!(
        reason(Repository::open(&root.0)),
        Some("unrecognized epoch schema".to_owned())
    );
}

/// The creator artifact and source must be non-empty regular files; an empty file
/// has a hash but is not a runnable generator or observed source.
#[test]
fn generator_files_must_be_non_empty() {
    let root = TempRoot::new("empty-generator");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let empty = root.0.join("empty.bin");
    std::fs::write(&empty, b"").expect("empty file must write");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    let refusal = "generator artifact/source must be a bounded regular file";
    assert_eq!(
        repository.register_generator(&empty, &source, 5, 10),
        Err(refusal.to_owned())
    );
    assert_eq!(
        repository.register_generator(&source, &empty, 5, 10),
        Err(refusal.to_owned())
    );
}

/// Reopening scans receipt names and refuses anything that is not a 16-digit hex
/// number, so receipt allocation cannot silently reset or collide.
#[test]
fn open_rejects_malformed_receipt_names() {
    let root = TempRoot::new("receipt-names");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let receipts = root.0.join("receipts");
    for name in ["bad.json", "zzzzzzzzzzzzzzzz.json", "0000000000000000.txt"] {
        std::fs::write(receipts.join(name), b"{}").expect("receipt must write");
        assert_eq!(
            Repository::open(&root.0).err(),
            Some("invalid receipt ID".to_owned()),
            "receipt {name} must be refused"
        );
        std::fs::remove_file(receipts.join(name)).expect("receipt must remove");
    }
    std::fs::write(receipts.join("0000000000000000.json"), b"{}").expect("receipt must write");
    assert_eq!(
        Repository::open(&root.0)
            .expect("valid receipt name must reopen")
            .active_id()
            .len(),
        64
    );
    std::fs::remove_file(receipts.join("0000000000000000.json")).expect("receipt must remove");
    std::fs::write(receipts.join("ffffffffffffffff.json"), b"{}").expect("receipt must write");
    assert_eq!(
        Repository::open(&root.0).err(),
        Some("receipts exhausted".to_owned())
    );
}

/// `record` names a receipt with 16 lower-case hex digits, so reopening refuses
/// any other spelling `u64::from_str_radix` would parse: a sign, or upper-case
/// digits, which would give one receipt ID a second file.
#[test]
fn open_refuses_receipt_names_that_record_never_writes() {
    let root = TempRoot::new("receipt-spellings");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let receipts = root.0.join("receipts");
    for name in [
        "+000000000000000.json",
        "-000000000000000.json",
        "000000000000000A.json",
        "ABCDEF0123456789.json",
    ] {
        std::fs::write(receipts.join(name), b"{}").expect("receipt must write");
        assert_eq!(
            Repository::open(&root.0).err(),
            Some("invalid receipt ID".to_owned()),
            "receipt {name} must be refused"
        );
        std::fs::remove_file(receipts.join(name)).expect("receipt must remove");
    }
    for name in ["000000000000000a.json", "abcdef0123456789.json"] {
        std::fs::write(receipts.join(name), b"{}").expect("receipt must write");
    }
    assert_eq!(Repository::open(&root.0).err(), None);
}

/// Registering the same generator bytes is an idempotent replay, and a different
/// artifact or source cannot replace or widen the creator registry.
#[test]
fn generator_registration_replays_and_never_widens() {
    let root = TempRoot::new("generator-registry");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    std::fs::write(&generator, b"#!/bin/sh\nexit 0\n").expect("generator must write");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");

    let first = repository
        .register_generator(&generator, &source, 5, 10)
        .expect("first registration must publish");
    assert_eq!(
        repository.register_generator(&generator, &source, 5, 10),
        Ok(first.clone())
    );

    let artifact_hash = blake3::hash(&std::fs::read(&generator).expect("artifact must read"))
        .to_hex()
        .to_string();
    let installed = root.0.join(format!("generator.{artifact_hash}.bin"));
    std::fs::set_permissions(&installed, std::fs::Permissions::from_mode(0o600))
        .expect("installed artifact must become writable for tamper fixture");
    std::fs::write(&installed, b"tampered generator").expect("artifact must be tampered");
    assert_eq!(
        repository.register_generator(&generator, &source, 5, 10),
        Err("creator generator registry cannot be replaced or widened".to_owned())
    );

    std::fs::write(&generator, b"#!/bin/sh\nexit 1\n").expect("generator must rewrite");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    assert_eq!(
        repository.register_generator(&generator, &source, 5, 10),
        Err("creator generator registry cannot be replaced or widened".to_owned())
    );
    assert_eq!(repository.active_id(), first);
}

/// Plan registration refuses a bad task namespace, a seed outside the registered
/// schedule, a non-canonical scenario, and a scenario over the epoch byte bound.
#[test]
fn plan_registration_refuses_malformed_scenarios() {
    let root = TempRoot::new("plan-shape");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    std::fs::write(
        &generator,
        "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
    )
    .expect("generator must write");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = |seed: u64| {
        serde_json::json!({
            "format": "rwkv-clm-swarm-scenario",
            "name": "cooperative-2",
            "seed": seed,
            "agents": ["a0", "a1"],
            "tasks": [
                {"id": "train-t1", "assignee": "a0", "question": "q1"},
                {"id": "train-t2", "assignee": "a1", "question": "q2"},
            ],
        })
        .to_string()
    };

    assert_eq!(
        repository.register_plan(&scenario(7), "Train-"),
        Err("invalid creator task namespace".to_owned())
    );
    assert_eq!(
        repository.register_plan(&scenario(11), "train-"),
        Err("scenario outside creator-owned TRAIN schedule".to_owned())
    );
    assert_eq!(
        repository.register_plan(&scenario(4), "train-"),
        Err("scenario outside creator-owned TRAIN schedule".to_owned())
    );
    let pretty = serde_json::to_string_pretty(
        &serde_json::from_str::<serde_json::Value>(&scenario(7)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        repository.register_plan(&pretty, "train-"),
        Err("scenario must be canonical generated JSON".to_owned())
    );
    let oversized = format!("{}{}", scenario(7), " ".repeat(1024 * 1024));
    assert_eq!(
        repository.register_plan(&oversized, "train-"),
        Err("scenario too large".to_owned())
    );
    let mut exact_value: serde_json::Value = serde_json::from_str(&scenario(7)).unwrap();
    exact_value["padding"] = serde_json::Value::String(String::new());
    let empty_size = serde_json::to_string(&exact_value).unwrap().len();
    exact_value["padding"] = serde_json::Value::String("x".repeat(1024 * 1024 - empty_size));
    let exact = serde_json::to_string(&exact_value).unwrap();
    assert_eq!(exact.len(), 1024 * 1024);
    assert_eq!(
        repository.register_plan(&exact, "train-"),
        Err("scenario differs from pinned creator-owned generator output".to_owned())
    );
    let prefix = "a".repeat(32);
    let mut boundary_scenario: serde_json::Value =
        serde_json::from_str(&scenario(7)).expect("scenario must parse");
    boundary_scenario["tasks"][0]["id"] = format!("{prefix}t1").into();
    boundary_scenario["tasks"][1]["id"] = format!("{prefix}t2").into();
    assert!(
        repository
            .register_plan(&boundary_scenario.to_string(), &prefix)
            .is_ok()
    );
    assert!(repository.register_plan(&scenario(7), "train-").is_ok());
}

/// A plan's scenario must be the pinned generator's output byte for byte: the
/// same JSON value with its keys in another order is another encoding, and its
/// hash would register one generated scenario under a second identity.
#[test]
fn a_scenario_must_keep_the_generator_key_order() {
    let root = TempRoot::new("scenario-key-order");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source, _, _) = two_plans(&mut repository, &root.0);
    let active = repository.active_id().to_owned();
    let refusal = Err("scenario differs from pinned creator-owned generator output".to_owned());
    let first = r#"{"id":"train-t1","assignee":"a0","question":"q7-1"}"#;
    let second = r#"{"id":"train-t2","assignee":"a0","question":"q7-2"}"#;
    let head = r#""format":"rwkv-clm-swarm-scenario","name":"cooperative-2""#;
    let agents = r#""agents":["a0","a0"]"#;

    for reordered in [
        format!(r#"{{"seed":7,{head},{agents},"tasks":[{first},{second}]}}"#),
        format!(r#"{{{head},"seed":7,"tasks":[{first},{second}],{agents}}}"#),
        format!(
            r#"{{{head},"seed":7,{agents},"tasks":[{{"assignee":"a0","id":"train-t1","question":"q7-1"}},{second}]}}"#
        ),
        format!(
            r#"{{{head},"seed":7,{agents},"tasks":[{first},{{"id":"train-t2","question":"q7-2","assignee":"a0"}}]}}"#
        ),
    ] {
        assert_eq!(
            repository
                .register_plan(&reordered, "train-")
                .map(|(uid, _)| uid),
            refusal,
            "scenario {reordered}"
        );
    }
    assert_eq!(repository.active_id(), active);

    let canonical = format!(r#"{{{head},"seed":7,{agents},"tasks":[{first},{second}]}}"#);
    assert_eq!(canonical, generated_scenario(7, "train-"));
    let (again, _) = repository
        .register_plan(&canonical, "train-")
        .expect("the generator's own bytes must register again");
    assert_eq!(
        repository.plan(&again).map(|plan| &plan.scenario_blake3),
        repository.plan(&source).map(|plan| &plan.scenario_blake3)
    );
}

/// Every reviewed generator identity field is independently required, and the
/// stdout byte ceiling refuses an otherwise valid JSON value with excess padding.
#[test]
fn reviewed_generator_output_must_match_every_identity_and_stay_bounded() {
    use std::os::unix::fs::PermissionsExt;

    let mut canonical = serde_json::json!({
        "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
        "agents":["a0","a1"], "tasks":[
            {"id":"t1","assignee":"a0","question":"q1"},
            {"id":"t2","assignee":"a1","question":"q2"}
        ]
    });
    for mutation in 0..4 {
        let root = TempRoot::new(&format!("generated-identity-{mutation}"));
        let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
        let generator = root.0.join("generator.sh");
        let mut output = canonical.clone();
        match mutation {
            0 => output["format"] = "unexpected".into(),
            1 => output["name"] = "unexpected".into(),
            2 => output["seed"] = 8.into(),
            _ => output["agents"] = serde_json::json!(["a0"]),
        }
        let output = serde_json::to_string(&output).unwrap();
        std::fs::write(&generator, format!("#!/bin/sh\nprintf '%s' '{output}'\n"))
            .expect("generator must write");
        std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
            .expect("generator must be executable");
        let source = root.0.join("source.bin");
        std::fs::write(&source, b"source bytes").expect("source must write");
        repository
            .register_generator(&generator, &source, 5, 10)
            .expect("generator must register");
        canonical["format"] = "rwkv-clm-swarm-scenario".into();
        let scenario = canonical.to_string();
        assert_eq!(
            repository.register_plan(&scenario, "train-").unwrap_err(),
            "reviewed generator produced a non-cooperative plan"
        );
    }

    let root = TempRoot::new("generated-output-bound");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    let output = serde_json::json!({
        "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
        "agents":["a0","a1"], "tasks":[
            {"id":"t1","assignee":"a0","question":"q1"},
            {"id":"t2","assignee":"a1","question":"q2"}
        ]
    })
    .to_string();
    let padded = format!("{}{}", output, " ".repeat(1024 * 1024 + 1 - output.len()));
    std::fs::write(&generator, format!("#!/bin/sh\nprintf '%s' '{padded}'\n"))
        .expect("generator must write");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = serde_json::json!({
        "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
        "agents":["a0","a1"], "tasks":[
            {"id":"train-t1","assignee":"a0","question":"q1"},
            {"id":"train-t2","assignee":"a1","question":"q2"}
        ]
    })
    .to_string();
    assert_eq!(
        repository.register_plan(&scenario, "train-").unwrap_err(),
        "generator stdout exceeded 1 MiB"
    );

    let root = TempRoot::new("generated-output-exact-bound");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    let exact_output = format!("{}{}", output, " ".repeat(1024 * 1024 - output.len()));
    std::fs::write(
        &generator,
        format!("#!/bin/sh\nprintf '%s' '{exact_output}'\n"),
    )
    .expect("generator must write");
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source bytes").expect("source must write");
    repository
        .register_generator(&generator, &source, 5, 10)
        .expect("generator must register");
    let scenario = serde_json::json!({
        "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
        "agents":["a0","a1"], "tasks":[
            {"id":"train-t1","assignee":"a0","question":"q1"},
            {"id":"train-t2","assignee":"a1","question":"q2"}
        ]
    })
    .to_string();
    assert!(repository.register_plan(&scenario, "train-").is_ok());
}

/// Each manifest policy field is checked when an existing repository is opened;
/// a well-formed but policy-divergent on-disk manifest cannot admit a plan.
#[test]
fn plan_admission_rechecks_all_manifest_policy_fields() {
    use std::os::unix::fs::PermissionsExt;

    for mutation in 0..3 {
        let root = TempRoot::new(&format!("manifest-policy-{mutation}"));
        let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
        let generator = root.0.join("generator.sh");
        std::fs::write(
            &generator,
            "#!/bin/sh\nprintf '{\"format\":\"rwkv-clm-swarm-scenario\",\"name\":\"cooperative-2\",\"seed\":%s,\"agents\":[\"a0\",\"a1\"],\"tasks\":[{\"id\":\"t1\",\"assignee\":\"a0\",\"question\":\"q1\"},{\"id\":\"t2\",\"assignee\":\"a1\",\"question\":\"q2\"}]}' \"$6\"\n",
        ).expect("generator must write");
        std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
            .expect("generator must be executable");
        let source = root.0.join("source.bin");
        std::fs::write(&source, b"source bytes").expect("source must write");
        repository
            .register_generator(&generator, &source, 5, 10)
            .expect("generator must register");
        let artifact_hash = blake3::hash(&std::fs::read(&generator).unwrap())
            .to_hex()
            .to_string();
        let source_hash = blake3::hash(b"source bytes").to_hex().to_string();
        let mut manifest = serde_json::json!({
            "artifact_blake3":artifact_hash, "source_blake3":source_hash,
            "version":"rwkv-clm cooperative(2)/v1", "seed_first":5, "seed_last":10,
            "domain":"creator-generated-synthetic-cooperative", "split":"TRAIN",
            "uid_prefix":"train-"
        });
        match mutation {
            0 => manifest["domain"] = "other-domain".into(),
            1 => manifest["split"] = "TEST".into(),
            _ => manifest["uid_prefix"] = "test-".into(),
        }
        let epoch = serde_json::json!({
            "schema":"neural-stream.creator-owned-disjoint-train-episodes.v3",
            "parent":null, "generator":manifest, "plans":[], "runs":[], "grants":[],
            "withdrawn":[], "successors":[]
        });
        let bytes = serde_json::to_vec(&epoch).unwrap();
        let id = blake3::hash(&bytes).to_hex().to_string();
        std::fs::write(root.0.join("epochs").join(&id), bytes).expect("epoch must write");
        let active = root.0.join("active");
        std::fs::remove_file(&active).expect("pointer must be removed before rewrite");
        std::fs::write(&active, id).expect("active pointer must write");
        repository = Repository::open(&root.0).expect("crafted epoch must reopen");
        let scenario = serde_json::json!({
            "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
            "agents":["a0","a1"], "tasks":[
                {"id":"train-t1","assignee":"a0","question":"q1"},
                {"id":"train-t2","assignee":"a1","question":"q2"}
            ]
        })
        .to_string();
        assert_eq!(
            repository.register_plan(&scenario, "train-"),
            Err("scenario outside creator-owned TRAIN schedule".to_owned())
        );
    }
}

/// File guards accept their inclusive byte ceiling and refuse directories with
/// the documented regular-file error.
#[test]
fn generator_file_bounds_and_file_type_are_inclusive_and_fail_closed() {
    let root = TempRoot::new("generator-bounds");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    std::fs::write(&generator, b"#!/bin/sh\nexit 0\n").expect("generator must write");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"s".repeat(1024 * 1024)).expect("bounded source must write");
    let directory = root.0.join("directory.bin");
    std::fs::create_dir(&directory).expect("directory must create");
    assert_eq!(
        repository.register_generator(&directory, &source, 0, 1),
        Err("generator artifact/source must be a bounded regular file".to_owned())
    );
    assert!(
        repository
            .register_generator(&generator, &source, 0, 1)
            .is_ok()
    );
}

/// The creator schedule admits its exact maximum span and rejects the next
/// larger span; task prefixes admit 32 bytes but refuse 33.
#[test]
fn creator_schedule_and_namespace_use_inclusive_limits() {
    let root = TempRoot::new("schedule-boundary");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let generator = root.0.join("generator.sh");
    std::fs::write(&generator, b"#!/bin/sh\nexit 0\n").expect("generator must write");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&generator, std::fs::Permissions::from_mode(0o700))
        .expect("generator must be executable");
    let source = root.0.join("source.bin");
    std::fs::write(&source, b"source").expect("source must write");
    assert!(
        repository
            .register_generator(&generator, &source, 0, 1_000_000)
            .is_ok()
    );
    assert_eq!(
        repository.register_generator(&generator, &source, 0, 1_000_001),
        Err("invalid creator seed schedule".to_owned())
    );
    let scenario = serde_json::json!({
        "format":"rwkv-clm-swarm-scenario", "name":"cooperative-2", "seed":7,
        "agents":["a0","a1"], "tasks":[
            {"id":"train-t1","assignee":"a0","question":"q1"},
            {"id":"train-t2","assignee":"a1","question":"q2"}
        ]
    })
    .to_string();
    assert_eq!(
        repository.register_plan(&scenario, &format!("{}x", "a".repeat(32))),
        Err("invalid creator task namespace".to_owned())
    );
}

/// A valid epoch exactly at the byte ceiling remains readable, while append-run
/// refuses an answer one byte above its consumer-visible bound.
#[test]
fn epoch_and_answer_byte_boundaries_are_enforced() {
    let root = TempRoot::new("epoch-boundary");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let active = root.0.join("active");
    let original_id = std::fs::read_to_string(&active).expect("pointer must read");
    let original = std::fs::read(root.0.join("epochs").join(original_id)).expect("epoch must read");
    let mut exact = original.clone();
    exact.resize(1024 * 1024, b' ');
    let id = blake3::hash(&exact).to_hex().to_string();
    std::fs::write(root.0.join("epochs").join(&id), exact).expect("epoch must write");
    std::fs::remove_file(&active).expect("active pointer must be removed before rewrite");
    std::fs::write(&active, id).expect("active pointer must write");
    assert_eq!(
        Repository::open(&root.0)
            .expect("exact epoch bound must open")
            .active_id()
            .len(),
        64
    );

    let root = TempRoot::new("answer-boundary");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let uid = registered_plan(&mut repository, &root.0);
    assert_eq!(
        repository.append_run(
            &uid,
            &"ab".repeat(32),
            vec![
                episode("train-t1", "a0", &"x".repeat(4097)),
                episode("train-t2", "a1", "two")
            ],
        ),
        Err("source outcome differs from its registered assignment".to_owned())
    );
    assert!(
        repository
            .append_run(
                &uid,
                &"ab".repeat(32),
                vec![
                    episode("train-t1", "a0", &"x".repeat(4096)),
                    episode("train-t2", "a1", "two")
                ],
            )
            .is_ok()
    );
}

/// The canonical scenario the `two_plans` generator emits for one seed, with its
/// task identities under `prefix`.
fn generated_scenario(seed: u8, prefix: &str) -> String {
    serde_json::json!({
        "format": "rwkv-clm-swarm-scenario",
        "name": "cooperative-2",
        "seed": seed,
        "agents": ["a0", "a0"],
        "tasks": [
            {"id": format!("{prefix}t1"), "assignee": "a0", "question": format!("q{seed}-1")},
            {"id": format!("{prefix}t2"), "assignee": "a0", "question": format!("q{seed}-2")},
        ],
    })
    .to_string()
}

/// A creator task namespace may use lowercase letters, digits and hyphens.
#[test]
fn a_task_namespace_may_contain_digits() {
    let root = TempRoot::new("digit-namespace");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let _ = two_plans(&mut repository, &root.0);
    let (uid, _) = repository
        .register_plan(&generated_scenario(9, "train2-"), "train2-")
        .expect("a namespace with a digit must register");
    repository
        .append_run(
            &uid,
            &"ef".repeat(32),
            vec![
                episode("train2-t1", "a0", "one"),
                episode("train2-t2", "a0", "two"),
            ],
        )
        .expect("the plan's tasks carry the digit namespace");
}

/// A grant and its query are scoped to one exact source task: the query serves
/// that task's own answer, and withdrawing another task of the same run, or the
/// same task of another run, blocks neither a later grant nor its query.
#[test]
fn grants_and_queries_are_scoped_to_one_exact_source_task() {
    use neural_stream_memory_ir_case_service::repository::Grant;

    let root = TempRoot::new("source-scope");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (first, second, _) = two_plans(&mut repository, &root.0);
    let (third, _) = repository
        .register_plan(&generated_scenario(9, "train-"), "train-")
        .expect("third plan must register");
    repository
        .append_run(
            &third,
            &"ef".repeat(32),
            vec![
                episode("train-t1", "a0", "three"),
                episode("train-t2", "a0", "four"),
            ],
        )
        .expect("third run must append");
    let grant = |source_task: &str, target_task: &str, secret: &[u8]| Grant {
        principal: "a0".to_owned(),
        target_uid: second.clone(),
        target_task: target_task.to_owned(),
        source_uid: first.clone(),
        source_task: source_task.to_owned(),
        capability_blake3: blake3::hash(secret).to_hex().to_string(),
        valid_until: i64::MAX,
    };
    let query =
        |repository: &mut Repository, source_task: &str, target_task: &str, secret: &[u8]| {
            let epoch = repository.active_id().to_owned();
            repository
                .query(
                    "a0",
                    (&second, target_task),
                    (&first, source_task),
                    &epoch,
                    secret,
                )
                .map(|(episode, _)| episode.answer)
        };

    // The second task of the source run is served with its own answer.
    let later = [0x21_u8; 32];
    repository
        .authorize_target(vec![grant("train-t2", "train-t1", &later)])
        .expect("grant from the second task must publish");
    assert_eq!(
        query(&mut repository, "train-t2", "train-t1", &later),
        Ok("two".to_owned())
    );

    // Withdraw that task, and the same-named task of an unrelated run.
    repository
        .retract(&first, "train-t2")
        .expect("source task must withdraw");
    repository
        .retract(&third, "train-t1")
        .expect("unrelated task must withdraw");
    assert_eq!(
        query(&mut repository, "train-t2", "train-t1", &later),
        Err("unavailable".to_owned())
    );

    let earlier = [0x22_u8; 32];
    repository
        .authorize_target(vec![grant("train-t1", "train-t2", &earlier)])
        .expect("an unwithdrawn source task must still be grantable");
    assert_eq!(
        query(&mut repository, "train-t1", "train-t2", &earlier),
        Ok("one".to_owned())
    );
}

/// What a persisted regular file is replaced with to check how it is read.
#[derive(Clone, Copy, Debug)]
enum Replacement {
    Fifo,
    Directory,
    Symlink,
    /// A regular file that reports 2^62 bytes, all of them a hole.
    Sparse,
}

/// Run `operation` on its own thread and return its result, or an error when it
/// is still running after five seconds because it waits for a writer on `fifo`.
/// The FIFO is then opened for writing until the thread ends, so a test reports
/// the wait instead of hanging.
fn without_waiting<T: Send + 'static>(
    fifo: &std::path::Path,
    operation: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = sender.send(operation());
    });
    let outcome = match receiver.recv_timeout(std::time::Duration::from_secs(5)) {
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
                match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
            }
            Err("waited for a writer on a FIFO".to_owned())
        }
    };
    worker.join().expect("operation must not panic");
    outcome
}

/// Replace the regular file at `path` with `replacement` (a symlink points at a
/// copy of the same bytes and mode), run `operation` through `without_waiting`,
/// then restore the original file.
fn with_replaced<T: Send + 'static>(
    path: &std::path::Path,
    replacement: Replacement,
    operation: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let original = std::fs::read(path).expect("persisted file must read");
    let permissions = std::fs::metadata(path)
        .expect("persisted file must stat")
        .permissions();
    let elsewhere = path.with_extension("elsewhere");
    std::fs::remove_file(path).expect("persisted file must remove");
    match replacement {
        Replacement::Fifo => rustix::fs::mkfifoat(
            rustix::fs::CWD,
            path,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .expect("fifo must create"),
        Replacement::Directory => std::fs::create_dir(path).expect("directory must create"),
        Replacement::Sparse => std::fs::File::create(path)
            .and_then(|file| file.set_len(1 << 62))
            .expect("sparse file must create"),
        Replacement::Symlink => {
            std::fs::write(&elsewhere, &original).expect("copy must write");
            std::fs::set_permissions(&elsewhere, permissions.clone()).expect("copy must chmod");
            std::os::unix::fs::symlink(&elsewhere, path).expect("symlink must create");
        }
    }
    let outcome = without_waiting(path, operation);
    match replacement {
        Replacement::Directory => std::fs::remove_dir(path).expect("directory must remove"),
        Replacement::Fifo | Replacement::Symlink | Replacement::Sparse => {
            std::fs::remove_file(path).expect("replacement must remove")
        }
    }
    let _ = std::fs::remove_file(&elsewhere);
    std::fs::write(path, original).expect("persisted file must restore");
    std::fs::set_permissions(path, permissions).expect("persisted file must chmod");
    outcome
}

/// The message for a symlink at the final component of a path opened without
/// following it.
const NOT_FOLLOWED: &str = "Too many levels of symbolic links (os error 40)";

/// Reopening reads the active pointer and the epoch it names only as regular
/// files within their bounds: a FIFO is refused without waiting for a writer, a
/// directory or a sparse file reporting 2^62 bytes with the file's own refusal,
/// before anything is read or allocated, and a symlink is not followed even to
/// the same bytes. A filesystem that cannot hold the sparse file (EFBIG) skips
/// those two cases.
#[test]
fn open_reads_only_regular_pointer_and_epoch_files() {
    let root = TempRoot::new("persisted-reads");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let pointer = root.0.join("active");
    let id = std::fs::read_to_string(&pointer).expect("pointer must read");
    let epoch = root.0.join("epochs").join(id);
    let reopen = |path: &std::path::Path, replacement| {
        let root = root.0.clone();
        with_replaced(path, replacement, move || Repository::open(&root).err())
    };
    let refused = |message: &str| Ok(Some(message.to_owned()));

    assert_eq!(
        reopen(&epoch, Replacement::Fifo),
        refused("epoch content differs")
    );
    assert_eq!(
        reopen(&epoch, Replacement::Directory),
        refused("epoch content differs")
    );
    assert_eq!(reopen(&epoch, Replacement::Symlink), refused(NOT_FOLLOWED));
    assert_eq!(
        reopen(&pointer, Replacement::Fifo),
        refused("invalid epoch pointer")
    );
    assert_eq!(
        reopen(&pointer, Replacement::Directory),
        refused("invalid epoch pointer")
    );
    assert_eq!(
        reopen(&pointer, Replacement::Symlink),
        refused(NOT_FOLLOWED)
    );
    let probe = root.0.join("sparse-probe");
    let sparse = std::fs::File::create(&probe)
        .expect("probe must create")
        .set_len(1 << 62);
    std::fs::remove_file(&probe).expect("probe must remove");
    match sparse {
        Ok(()) => {
            assert_eq!(
                reopen(&epoch, Replacement::Sparse),
                refused("epoch content differs")
            );
            assert_eq!(
                reopen(&pointer, Replacement::Sparse),
                refused("invalid epoch pointer")
            );
        }
        Err(error) => assert_eq!(
            error.raw_os_error(),
            Some(rustix::io::Errno::FBIG.raw_os_error())
        ),
    }
    assert_eq!(Repository::open(&root.0).err(), None);
}

/// A query reads the active pointer and the epochs it serves only as regular
/// files, so a FIFO among them is answered as unavailable instead of holding the
/// single-threaded service until a writer appears.
#[test]
fn a_query_does_not_wait_on_a_fifo_pointer_or_epoch() {
    let root = TempRoot::new("query-reads");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let (source_uid, target_uid, _) = two_plans(&mut repository, &root.0);
    let secret = [0x5a_u8; 32];
    let epoch = repository
        .authorize_target(vec![
            neural_stream_memory_ir_case_service::repository::Grant {
                principal: "a0".to_owned(),
                target_uid: target_uid.clone(),
                target_task: "train-t2".to_owned(),
                source_uid: source_uid.clone(),
                source_task: "train-t1".to_owned(),
                capability_blake3: blake3::hash(&secret).to_hex().to_string(),
                valid_until: i64::MAX,
            },
        ])
        .expect("grant must publish");
    let ask = |path: &std::path::Path| {
        let mut repository = Repository::open(&root.0).expect("repository must reopen");
        let (target_uid, source_uid, epoch) =
            (target_uid.clone(), source_uid.clone(), epoch.clone());
        with_replaced(path, Replacement::Fifo, move || {
            repository
                .query(
                    "a0",
                    (&target_uid, "train-t2"),
                    (&source_uid, "train-t1"),
                    &epoch,
                    &secret,
                )
                .map(|(episode, _)| episode.answer)
        })
    };

    let unavailable = Ok(Err("unavailable".to_owned()));
    assert_eq!(ask(&root.0.join("epochs").join(&epoch)), unavailable);
    assert_eq!(ask(&root.0.join("active")), unavailable);
    assert_eq!(
        repository
            .query(
                "a0",
                (&target_uid, "train-t2"),
                (&source_uid, "train-t1"),
                &epoch,
                &secret
            )
            .map(|(episode, _)| episode.answer),
        Ok("one".to_owned())
    );
}

/// Plan admission and a registration replay read the pinned generator copy only
/// as a regular file: a FIFO is refused without waiting, and a symlink is not
/// followed, even to a copy with the pinned bytes.
#[test]
fn the_pinned_generator_is_read_only_as_a_regular_file() {
    let root = TempRoot::new("pinned-reads");
    let mut repository = Repository::new(&root.0).expect("fresh repository must initialize");
    let _ = two_plans(&mut repository, &root.0);
    let generator = root.0.join("generator.sh");
    let source = root.0.join("source.bin");
    let pinned = root.0.join(format!(
        "generator.{}.bin",
        blake3::hash(&std::fs::read(&generator).expect("generator must read")).to_hex()
    ));
    let admit = |replacement| {
        let root = root.0.clone();
        with_replaced(&pinned, replacement, move || {
            Repository::open(&root)
                .expect("repository must reopen")
                .register_plan(&generated_scenario(9, "train-"), "train-")
                .map(|(uid, _)| uid.len())
        })
    };
    let replay = |replacement| {
        let (root, generator, source) = (root.0.clone(), generator.clone(), source.clone());
        with_replaced(&pinned, replacement, move || {
            Repository::open(&root)
                .expect("repository must reopen")
                .register_generator(&generator, &source, 5, 10)
                .map(|epoch| epoch.len())
        })
    };
    let irregular = Ok(Err(
        "generator artifact/source must be a bounded regular file".to_owned(),
    ));
    let not_followed = Ok(Err(NOT_FOLLOWED.to_owned()));

    assert_eq!(admit(Replacement::Fifo), irregular);
    assert_eq!(admit(Replacement::Symlink), not_followed);
    assert_eq!(replay(Replacement::Fifo), irregular);
    assert_eq!(replay(Replacement::Symlink), not_followed);
    assert_eq!(
        repository
            .register_plan(&generated_scenario(9, "train-"), "train-")
            .map(|(uid, _)| uid.len()),
        Ok(70)
    );
    assert_eq!(
        repository.register_generator(&generator, &source, 5, 10),
        Ok(repository.active_id().to_owned())
    );
}

/// The service reads its stored issuer key only as a regular file of 32 bytes:
/// a FIFO is refused without waiting, a directory and a longer file with the
/// key's own refusal, and a symlink is not followed. A live socket stops a start
/// whose key was read, so every case returns.
#[test]
fn serve_reads_only_a_regular_issuer_key() {
    use neural_stream_memory_ir_case_service::repository::ipc::serve;

    let root = TempRoot::new("issuer-key");
    drop(Repository::new(&root.0).expect("fresh repository must initialize"));
    let key = root.0.join("issuer.key");
    std::fs::write(&key, [7_u8; 32]).expect("key must write");
    let _live = std::os::unix::net::UnixListener::bind(root.0.join("case-memory.sock"))
        .expect("live socket must bind");
    let start = |replacement| {
        let root = root.0.clone();
        with_replaced(&key, replacement, move || serve(&root))
    };
    let invalid = Ok(Err("invalid stored issuer key".to_owned()));

    assert_eq!(start(Replacement::Fifo), invalid);
    assert_eq!(start(Replacement::Directory), invalid);
    assert_eq!(
        start(Replacement::Symlink),
        Ok(Err(NOT_FOLLOWED.to_owned()))
    );
    assert_eq!(
        serve(&root.0),
        Err("existing socket is not a stale service socket".to_owned())
    );
    std::fs::remove_file(&key).expect("key must remove");
    std::fs::write(&key, [7_u8; 33]).expect("key must write");
    assert_eq!(serve(&root.0), Err("invalid stored issuer key".to_owned()));
}
