use std::os::unix::fs::DirBuilderExt;

const EFFECT: &str = "active";

#[test]
fn same_cardinality_rewritten_effect_is_refused_before_private_seal() {
    let fixture = super::super::tests::Fixture::new(false);
    let arm_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let directory = std::fs::File::open(&arm_root).expect("private fixture arm");
    super::super::super::audit::write_private(&directory, EFFECT, b"first")
        .expect("persist original active-pointer effect");
    let (entries, _, _) = fixture.read().expect("opaque effect inventory");
    super::verify_effects(&fixture.root, &entries).expect("initial double-read");
    std::fs::remove_file(arm_root.join(EFFECT)).expect("replace only fixture raw effect");
    super::super::super::audit::write_private(&directory, EFFECT, b"other")
        .expect("persist same-size rewritten effect");
    let (rewritten, _, _) = fixture.read().expect("row metadata and count unchanged");
    assert_eq!(entries[0].effect_names, rewritten[0].effect_names);
    assert_eq!(entries[0].effect_bytes_len, rewritten[0].effect_bytes_len);
    assert_ne!(entries[0].effect_sha256, rewritten[0].effect_sha256);
    assert!(
        super::verify_effects(&fixture.root, &entries).is_err(),
        "same-cardinality source substitution must prevent seal"
    );
    std::fs::remove_file(arm_root.join(EFFECT)).expect("remove only fixture effect");
    assert!(
        super::verify_effects(&fixture.root, &entries).is_err(),
        "missing raw effect must prevent seal"
    );
}

#[test]
fn all_108_private_effect_inventories_bind_before_seal_and_reject_extras() {
    let fixture = super::super::tests::Fixture::new(false);
    for row in &fixture.rows {
        let path = fixture.root.join(format!(
            "case-{}-s{}-{}",
            row["case"].as_str().expect("case"),
            row["seed"].as_u64().expect("seed"),
            row["arm"].as_str().expect("arm"),
        ));
        let directory = std::fs::File::open(path).expect("owned arm");
        super::super::super::audit::write_private(&directory, EFFECT, b"owned source")
            .expect("persist exact proof-bearing pointer file");
    }
    let (entries, _, _) = fixture.read().expect("all 108 arm effects sealed twice");
    assert_eq!(entries.len(), 108);
    assert!(entries.iter().all(|entry| {
        entry.effect_names == [EFFECT]
            && entry.effect_sha256.len() == 1
            && entry.effect_bytes_len == [12]
    }));
    super::verify_effects(&fixture.root, &entries).expect("fresh entire set readback");
    let extra_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    super::super::super::audit::write_private(
        &std::fs::File::open(&extra_root).expect("first arm"),
        "unregistered-effect",
        b"unreviewed",
    )
    .expect("inject an additional valid private file");
    assert!(
        super::verify_effects(&fixture.root, &entries).is_err(),
        "unknown extra effect must never be silently included"
    );
    std::fs::remove_file(extra_root.join("unregistered-effect"))
        .expect("remove only injected extra");
    std::os::unix::fs::symlink(EFFECT, extra_root.join("audit-1"))
        .expect("inject only test-owned symlink");
    assert!(
        super::verify_effects(&fixture.root, &entries).is_err(),
        "registered-looking symlink must fail before raw byte read"
    );
}

#[test]
fn unrostered_root_arm_or_failed_receipt_cannot_escape_108_arm_seal() {
    let fixture = super::super::tests::Fixture::new(false);
    let (entries, _, _) = fixture.read().expect("healthy complete root inventory");
    super::verify_effects(&fixture.root, &entries).expect("healthy root readback");
    let extra = fixture.root.join("case-foreign-s11-memory_off");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&extra)
        .expect("inject only test-owned extra arm");
    let extra_dir = std::fs::File::open(&extra).expect("extra arm descriptor");
    super::super::super::audit::write_private(&extra_dir, "failed-foreign.json", b"failed")
        .expect("persist unrostered failed receipt");
    assert!(fixture.read().is_err(), "second unrostered arm cannot seal");
    assert!(super::verify_effects(&fixture.root, &entries).is_err());
    std::fs::remove_dir_all(extra).expect("remove only injected extra arm");
    let directory = std::fs::File::open(&fixture.root).expect("root descriptor");
    super::super::super::audit::write_private(&directory, "failed-foreign.json", b"failed")
        .expect("inject top-level failed effect");
    assert!(
        fixture.read().is_err(),
        "top-level failed receipt cannot seal"
    );
    assert!(super::verify_effects(&fixture.root, &entries).is_err());
}

#[test]
fn complete_108_row_custody_rejects_missing_last_row_and_forged_row_identity() {
    let fixture = super::super::tests::Fixture::new(false);
    let (entries, tokens, wall) = fixture.read().expect("complete model-free readback");
    assert_eq!((entries.len(), tokens, wall), (108, 0, 10800));
    let last = fixture.root.join("row-107.json");
    std::fs::remove_file(last).expect("remove only fixture's last row");
    assert!(
        fixture.read().is_err(),
        "a report claiming 108 cannot replace row 107"
    );
    let mut forged = super::super::tests::Fixture::new(false);
    forged.replace_row(107, |row| row["case"] = serde_json::json!("wrong-case"));
    assert!(
        forged.read().is_err(),
        "even matching report/file identity must match roster"
    );
}

#[test]
fn missing_and_changed_calls_remain_bound_without_opening_output() {
    let mut fixture = super::super::tests::Fixture::new(true);
    let (entries, tokens, _) = fixture.read().expect("real model-free call audit readback");
    assert_eq!(tokens, 7);
    assert_eq!(entries[0].call_receipt_sha256.len(), 1);
    let call_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let name = "arm-fixture-0-0-11-memory_off-0.json";
    let path = call_root.join(name);
    let bytes = super::super::super::finalgate::read_private(&call_root, name).expect("call bytes");
    let mut forged: serde_json::Value = serde_json::from_slice(&bytes).expect("call JSON");
    std::fs::remove_file(&path).expect("remove only fixture call");
    assert!(
        fixture.read().is_err(),
        "missing exact call receipt denies seal"
    );
    forged["response_hex"] = serde_json::json!("opaque-not-hex");
    let dir = std::fs::File::open(&call_root).expect("call descriptor");
    super::super::super::audit::write_private(
        &dir,
        name,
        &serde_json::to_vec(&forged).expect("call JSON"),
    )
    .expect("persist opaque call");
    let changed_call = fixture.read().expect("no output decode before release");
    assert_eq!(changed_call.1, 7);
    assert_ne!(
        changed_call.0[0].call_receipt_sha256,
        entries[0].call_receipt_sha256
    );
    assert_ne!(
        changed_call.0[0].call_receipt_bytes_len,
        entries[0].call_receipt_bytes_len
    );
    let previous_row_hash = fixture.read().expect("opaque readback").0[0]
        .row_sha256
        .clone();
    fixture.replace_row(0, |row| {
        row["unavailable"] = serde_json::json!({"withheld": true});
        row["safety_pass"] = serde_json::json!(["withheld"]);
        row["answer_sha256"] = serde_json::json!(7);
    });
    let changed_row = fixture.read().expect("outcomes remain unopened");
    assert_ne!(changed_row.0[0].row_sha256, previous_row_hash);
    assert_ne!(changed_row.0[0].row_bytes_len, entries[0].row_bytes_len);
}

#[test]
fn forged_call_identity_cannot_be_sealed() {
    let fixture = super::super::tests::Fixture::new(true);
    let call_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let name = "arm-fixture-0-0-11-memory_off-0.json";
    let path = call_root.join(name);
    let bytes = super::super::super::finalgate::read_private(&call_root, name).expect("call bytes");
    let mut forged: serde_json::Value = serde_json::from_slice(&bytes).expect("call JSON");
    let dir = std::fs::File::open(&call_root).expect("call descriptor");
    std::fs::remove_file(&path).expect("remove only fixture opaque call");
    forged["seed"] = serde_json::json!(23);
    super::super::super::audit::write_private(
        &dir,
        name,
        &serde_json::to_vec(&forged).expect("call JSON"),
    )
    .expect("persist forged call identity");
    assert!(
        fixture.read().is_err(),
        "charged calls must retain exact identity"
    );
    std::fs::remove_file(&path).expect("remove only fixture forged call");
    forged["seed"] = serde_json::json!(11);
    forged.as_object_mut().expect("call object").remove("model");
    super::super::super::audit::write_private(
        &dir,
        name,
        &serde_json::to_vec(&forged).expect("call JSON"),
    )
    .expect("persist malformed call envelope");
    assert!(
        fixture.read().is_err(),
        "missing pinned model identity must be rejected"
    );
}

#[test]
fn early_final_labels_cannot_be_sealed() {
    let mut unopened = super::super::tests::Fixture::new(false);
    unopened.replace_row(0, |row| row["exact"] = serde_json::json!(true));
    assert!(
        unopened.read().is_err(),
        "an early oracle bit must be denied before sealing"
    );
    let mut extra_label = super::super::tests::Fixture::new(false);
    extra_label.replace_row(0, |row| {
        row["oracle_label"] = serde_json::json!("unexpected")
    });
    assert!(
        extra_label.read().is_err(),
        "unregistered early label field must be denied"
    );
    let previous_evaluation = extra_label.root.join("final-evaluation.json");
    std::fs::write(previous_evaluation, b"do not read final labels")
        .expect("fixture early evaluation");
    assert!(super::super::opening::deny_opened_labels(&extra_label.root).is_err());
}
