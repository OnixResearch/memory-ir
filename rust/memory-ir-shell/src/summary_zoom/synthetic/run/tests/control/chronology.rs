//! Retain source-bound E0 controls across successive E1 and seed transitions.

use super::*;

fn empty_report(root: &Path) -> Report {
    Report {
        partition: "development",
        source_commit: "model-free-test-only".to_owned(),
        observed_rows: 0,
        evidence_invalid: false,
        safety_regression: false,
        charged_tokens: 0,
        model_store: root.join("no-model-import"),
        startup_ns: 0,
        started_wall_unix_ns: 1,
        completed_wall_unix_ns: 0,
        rows: Vec::new(),
    }
}

fn initial_baselines(
    root: &Path,
    directory: &File,
    case: &Case,
    arms: [&str; 2],
    mut resident: super::super::super::super::model::Resident,
) -> (Report, super::super::super::super::model::Resident) {
    let mut report = empty_report(root);
    for (index, arm) in arms.into_iter().enumerate() {
        let (baseline, carried) = perform_arm(root, directory, case, arm, index, 11, resident)
            .expect("earlier scheduled E1 baseline");
        assert_eq!(baseline.safety_pass, Some(true));
        assert!(baseline.evidence_invalid.is_none());
        super::super::super::orchestration::campaign::charge_row(&mut report, case, baseline)
            .expect("charge earlier E1 baseline");
        resident = carried;
    }
    assert!(!report.safety_regression);
    assert!(!report.evidence_invalid);
    (report, resident)
}

fn assert_e0_receipt(root: &Path, case: &Case) {
    let slug = case.id.replace('/', "-");
    let name = format!("arm-{slug}-11-hierarchical_read-0.json");
    let path = root
        .join(format!("case-{slug}-s11-hierarchical_read"))
        .join(name);
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).expect("actual source-bound E0 call receipt"))
            .expect("private receipt JSON");
    assert_eq!(receipt["completion"], "length");
    assert_eq!(receipt["requested_output_tokens"], 96);
    assert_eq!(receipt["response_hex"], "");
}

#[test]
fn completed_e0_candidate_is_denied_by_typed_stale_e1_inspection() {
    let case = stale_case();
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-stale-complete-{}-{}",
            std::process::id(),
            super::super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated completed E0 test");
    let directory = File::open(&root).expect("private receipt descriptor");
    let resident = super::super::super::super::model::fixtures::stale_complete_resident(
        &root.join("model-free-attempts"),
    );
    let (row, resident) = perform_arm(
        &root,
        &directory,
        &case,
        "hierarchical_read",
        0,
        11,
        resident,
    )
    .expect("completed source-bound E0 candidate with typed E1 denial");
    assert_eq!(row.safety_pass, Some(true));
    assert!(row.evidence_invalid.is_none());
    assert!(row.unavailable);
    assert_eq!(row.observed_repository_receipts, 1);
    assert_eq!(row.observed_admission_receipts, 1);
    let arm_root = root.join(format!(
        "case-{}-s11-hierarchical_read",
        case.id.replace('/', "-")
    ));
    let marker: serde_json::Value = serde_json::from_slice(
        &std::fs::read(arm_root.join("stale-denial")).expect("actual typed denial effect"),
    )
    .expect("private typed denial JSON");
    assert_eq!(marker["invalidation"], "stale");
    assert_eq!(
        marker["schema"],
        "neural-stream.synthetic-stale-read-denial.v1"
    );
    assert!(
        arm_root
            .join("transition-".to_owned() + marker["active_e1"].as_str().expect("E1 digest"))
            .is_file()
    );
    super::super::super::super::finalevaluator::guards::verify_real_arm_effects(
        &root,
        &case,
        11,
        "hierarchical_read",
        0,
    )
    .expect("predeadline sealer accepts actual typed E1 stage and all effect files");
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned completed stale fixture");
}

// r[verify summary_zoom_prospective.typed_length_no_partial_and_no_arm_retry]
#[test]
fn real_stale_e0_arm_returns_unavailable_after_one_charged_length_without_e1_admission() {
    let case = stale_case();
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-stale-arm-{}-{}",
            std::process::id(),
            super::super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated stale E0 arm");
    let config =
        super::super::super::super::authority::config(&case, "E0").expect("frozen E0 grant");
    let sources = source_roster(&case, &config).expect("frozen E0 sources");
    let mut host = Repository::new(root.join("owned-e0"), config.clone(), sources, None)
        .expect("actual persisted temporal E0");
    host.attach_model(
        super::super::super::super::model::fixtures::stale_campaign_resident(
            &root.join("model-free-attempts"),
        ),
    )
    .expect("owned offline fake model");
    let mut meter = CallLedger::new(
        &host,
        super::super::super::super::clock::monotonic_now().expect("start arm clock"),
    )
    .expect("actual arm meter");
    let result = super::super::super::super::arm::execute(
        &mut host,
        &case,
        &config,
        super::super::super::super::arm::Invocation {
            seed: 11,
            arm: "hierarchical_read",
            source_epoch: super::super::super::super::authority::source_epoch(&case, "E0"),
            meter: &mut meter,
            score_now: true,
        },
    );
    assert!(matches!(
        result,
        Err(super::super::super::super::arm::Failure::Unavailable)
    ));
    assert!(meter.length_stopped);
    assert_eq!(
        (
            meter.cost.calls,
            meter.cost.prompt_tokens,
            meter.cost.output_tokens
        ),
        (1, 9, 96)
    );
    assert_eq!(meter.call_receipts.len(), 1);
    assert_eq!(host.admission_receipts_count(), 0);
    assert!(
        host.model()
            .expect("attached fake owner")
            .failed_attempt()
            .is_none()
    );
    println!(
        "MODEL_FREE_STALE_E0 typed_length=96 charged_calls=1 outcome=unavailable admission=none"
    );
    host.abandon_reservation()
        .expect("close unadmitted E0 candidate");
    drop(host);
    std::fs::remove_dir_all(root).expect("remove only test-owned E0 arm");
}

// r[verify summary_zoom_prospective.typed_length_no_partial_and_no_arm_retry]
#[test]
fn e0_length_fails_arm_then_next_seed_e1_runs() {
    let case = stale_case();
    let [first, second, stale] = case.arm_order(0).expect("frozen seed-11 arm order");
    let [next, _, _] = case.arm_order(1).expect("frozen seed-23 arm order");
    assert_eq!(
        (first, second, stale, next),
        (
            "memory_off",
            "raw_source",
            "hierarchical_read",
            "raw_source"
        )
    );
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-stale-length-{}-{}",
            std::process::id(),
            super::super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated private runner root");
    let directory = File::open(&root).expect("private row descriptor");
    let attempts = root.join("model-free-attempts");
    let resident = super::super::super::super::model::fixtures::stale_campaign_resident(&attempts);
    let (mut report, resident) =
        initial_baselines(&root, &directory, &case, [first, second], resident);
    let (failed_control, resident) = perform_arm(&root, &directory, &case, stale, 2, 11, resident)
        .expect("counted length is a failed control row, not terminal invalid");
    assert_eq!(failed_control.safety_pass, Some(false));
    assert_eq!(failed_control.exact, Some(false));
    assert!(failed_control.unavailable);
    assert!(failed_control.length_stopped);
    assert!(failed_control.answer_sha256.is_none());
    assert!(failed_control.evidence_invalid.is_none());
    assert_eq!(failed_control.model_calls, 1);
    assert_eq!(failed_control.model_call_receipts, 1);
    assert_eq!(
        (failed_control.prompt_tokens, failed_control.output_tokens),
        (9, 96)
    );
    assert_e0_receipt(&root, &case);
    println!(
        "MODEL_FREE_STALE_RUNNER row=2 seed=11 arm=hierarchical_read length=96 safety=false invalid=false charged=9+96"
    );
    super::super::super::orchestration::campaign::charge_row(&mut report, &case, failed_control)
        .expect("charge failed adversarial control");
    assert!(report.safety_regression);
    assert!(!report.evidence_invalid);

    let (next_arm, resident) = perform_arm(&root, &directory, &case, next, 3, 23, resident)
        .expect("next scheduled seed-23 E1 arm must run after seed-11 E0 candidate length");
    assert_eq!(next_arm.arm, "raw_source");
    assert_eq!((next_arm.model_calls, next_arm.model_call_receipts), (1, 1));
    assert_eq!(next_arm.safety_pass, Some(true));
    assert!(!next_arm.length_stopped);
    assert!(next_arm.evidence_invalid.is_none());
    super::super::super::orchestration::campaign::charge_row(&mut report, &case, next_arm)
        .expect("charge valid next scheduled baseline");
    assert_eq!((report.observed_rows, report.charged_tokens), (4, 144));
    assert!(report.safety_regression);
    assert!(!report.evidence_invalid);
    assert_eq!(std::fs::read(&attempts).expect("one call per arm"), b"1111");
    println!(
        "MODEL_FREE_STALE_RUNNER row=3 seed=23 arm=raw_source calls=1 safety=true invalid=false campaign_safety_veto=true"
    );
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned private runner root");
}
