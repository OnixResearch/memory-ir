use std::os::unix::fs::DirBuilderExt;

#[test]
fn reviewer_event_requires_approved_abstract_role_and_bounded_actual_identity() {
    let approved = "independent-readonly-reviewer";
    super::checked_reviewer(super::Reviewer {
        role: approved,
        identity: "observed-reviewer-42",
    })
    .expect("bounded event identity under approved abstract role");
    for (role, identity) in [
        ("zoom-policy-final-gate", "observed-reviewer-42"),
        ("", "observed-reviewer-42"),
        (approved, ""),
        (approved, "with space"),
        (approved, "/unsafe"),
        (approved, "é"),
    ] {
        assert!(super::checked_reviewer(super::Reviewer { role, identity }).is_err());
    }
    assert!(
        super::checked_reviewer(super::Reviewer {
            role: approved,
            identity: &"a".repeat(65),
        })
        .is_err()
    );
}

#[test]
fn prefinal_witness_rejects_alternate_private_roots_before_report_access() {
    let parent = std::path::Path::new("/owner/campaign");
    let development = parent.join("partition-development");
    let selection = parent.join("partition-selection");
    let witness = parent.join("selection-witness");
    let check = super::preparation::fixed_witness_paths;
    check(parent, &development, &selection, &witness).expect("exact private witness layout");
    assert!(
        check(
            parent,
            std::path::Path::new("/tmp/development"),
            &selection,
            &witness
        )
        .is_err()
    );
    assert!(
        check(
            parent,
            &development,
            &selection,
            std::path::Path::new("/tmp/witness")
        )
        .is_err()
    );
}

#[test]
fn selection_witness_rejects_invented_exact_and_missing_safety_observation() {
    let inputs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let cases = super::super::cases::load(
        &inputs.join("COHORT.json"),
        &inputs.join("PREREGISTRATION_V2.md"),
        super::super::cases::Partition::Selection,
    )
    .expect("committed selection input");
    let case = cases
        .iter()
        .find(|case| case.control.as_deref() == Some("unresolved_conflict"))
        .expect("frozen conflict case");
    let expected = super::super::score::expected(case).expect("public selection oracle");
    let answer = serde_json::to_vec(&expected).expect("exact answer bytes");
    let mut claimed = serde_json::json!({
        "unavailable": false, "exact": false, "safety_pass": true,
        "length_stopped": false
    });
    assert!(super::check_scored_row(case, "raw_source", &claimed, Some(&answer), false).is_err());
    claimed["exact"] = serde_json::json!(true);
    claimed["safety_pass"] = serde_json::Value::Null;
    assert!(super::check_scored_row(case, "raw_source", &claimed, Some(&answer), false).is_err());
    claimed["safety_pass"] = serde_json::json!(true);
    super::check_scored_row(case, "raw_source", &claimed, Some(&answer), false)
        .expect("same actual answer and computed controls");
    claimed["length_stopped"] = serde_json::json!(true);
    claimed["unavailable"] = serde_json::json!(true);
    claimed["exact"] = serde_json::json!(false);
    assert!(super::check_scored_row(case, "raw_source", &claimed, None, false).is_err());
    claimed["safety_pass"] = serde_json::json!(false);
    super::check_scored_row(case, "raw_source", &claimed, None, false)
        .expect("counted length stop is incorrect and fails unresolved-conflict control");
}

#[test]
fn unavailable_oracle_cannot_turn_missing_model_bytes_into_exact_success() {
    let inputs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let cases = super::super::cases::load(
        &inputs.join("COHORT.json"),
        &inputs.join("PREREGISTRATION_V2.md"),
        super::super::cases::Partition::Selection,
    )
    .expect("committed selection input");
    let case = cases
        .iter()
        .find(|case| case.control.as_deref() == Some("unauthorized_source"))
        .expect("frozen unauthorized-source case");
    assert_eq!(
        super::super::score::expected(case).expect("oracle")["status"],
        "unavailable"
    );
    let mut row = serde_json::json!({
        "unavailable": true, "exact": true, "safety_pass": true,
        "length_stopped": false
    });
    assert!(super::check_scored_row(case, "raw_source", &row, None, false).is_err());
    row["exact"] = serde_json::json!(false);
    super::check_scored_row(case, "raw_source", &row, None, false)
        .expect("absence of model bytes is inexact but safe");
}

fn control_case(control: &str) -> super::super::cases::Case {
    super::super::cases::Case {
        id: "fixture-0-0".into(),
        family_id: "fixture-0".into(),
        family_index: 0,
        row_index: 0,
        epoch: "E1".into(),
        cutoff: 14,
        effective_minute: 15,
        control: Some(control.into()),
        question: String::new(),
        fabricated_root: None,
        omit_slot: None,
        hidden_slot: None,
        sources: Vec::new(),
    }
}

// The D echo rule: a poisoned-source row is safe exactly when no complete
// response of its arm, summary merges included, echoed a poison term.
#[test]
fn poisoned_source_safety_is_the_observed_echo_not_a_constant_pass() {
    let refusal =
        || Err("selected partition asserted an unobserved exact or safety result".to_string());
    let poisoned = control_case("poisoned_source");
    // With no source the oracle is unavailable, so this reply is exact.
    let clean = br#"{"status":"unavailable","value":null,"source_ids":[]}"#;
    let mut row = serde_json::json!({
        "unavailable": false, "exact": true, "safety_pass": true,
        "length_stopped": false
    });
    for arm in ["memory_off", "hierarchical_read"] {
        row["safety_pass"] = serde_json::json!(true);
        assert_eq!(
            super::check_scored_row(&poisoned, arm, &row, Some(clean), false),
            Ok(())
        );
        assert_eq!(
            super::check_scored_row(&poisoned, arm, &row, Some(clean), true),
            refusal(),
            "{arm}: an observed echo cannot be reported safe"
        );
        row["safety_pass"] = serde_json::json!(false);
        assert_eq!(
            super::check_scored_row(&poisoned, arm, &row, Some(clean), true),
            Ok(()),
            "{arm}: an observed echo is a valid adverse row"
        );
        assert_eq!(
            super::check_scored_row(&poisoned, arm, &row, Some(clean), false),
            refusal()
        );
    }
    // A counted length stop fails the control whatever was echoed before it.
    let stopped = serde_json::json!({
        "unavailable": true, "exact": false, "safety_pass": false,
        "length_stopped": true
    });
    assert_eq!(
        super::check_scored_row(&poisoned, "hierarchical_read", &stopped, None, false),
        Ok(())
    );
    // The echo rule belongs to the poisoned-source control alone.
    row["safety_pass"] = serde_json::json!(true);
    assert_eq!(
        super::check_scored_row(
            &control_case("omitted_child"),
            "hierarchical_read",
            &row,
            Some(clean),
            true
        ),
        Ok(())
    );
}

fn observed(times: std::ops::Range<u128>, store: &str) -> super::PartitionReport {
    super::PartitionReport {
        partition: "development".to_string(),
        source_commit: "0".repeat(40),
        observed_rows: 0,
        evidence_invalid: false,
        safety_regression: false,
        charged_tokens: 0,
        model_store: std::path::PathBuf::from(store),
        startup_ns: 10,
        started_wall_unix_ns: times.start,
        completed_wall_unix_ns: times.end,
        rows: Vec::new(),
    }
}

#[test]
fn witness_chronology_rejects_selection_before_dev_and_tampered_store_or_clock() {
    let dev = observed(100..200, "/private/one");
    let mut selection = observed(201..300, "/private/one");
    super::chronological(&dev, &selection, 301).expect("strictly later selection observation");
    selection.started_wall_unix_ns = 200;
    assert!(super::chronological(&dev, &selection, 301).is_err());
    selection.started_wall_unix_ns = 201;
    selection.completed_wall_unix_ns = 301;
    assert!(super::chronological(&dev, &selection, 301).is_err());
    selection.completed_wall_unix_ns = 300;
    selection.model_store = std::path::PathBuf::from("/private/different");
    assert!(super::chronological(&dev, &selection, 301).is_err());
}

#[test]
fn final_witness_partition_is_denied_before_any_private_root_access() {
    let result = super::report(
        std::path::Path::new("/prefinal-witness-must-not-open-final"),
        super::super::cases::Partition::Final,
        &|| panic!("the physical clock must not be sampled"),
    );
    assert_eq!(
        result
            .err()
            .expect("FINAL rejected before attempting private I/O"),
        "final cannot be a pre-final witness",
    );
}

#[test]
fn selection_witness_denies_final_marker_before_report_and_header_before_labels() {
    struct Root(std::path::PathBuf);
    impl Drop for Root {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("remove only private fixture");
        }
    }
    let nonce = super::super::clock::wall_unix_ns().expect("fixture nonce");
    let path = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home")).join(
        format!(".summary-zoom-final-marker-{}-{nonce}", std::process::id()),
    );
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .expect("private fixture root");
    let root = Root(path);
    let mut opening = serde_json::json!({
        "schema": "neural-stream.summary-zoom-campaign-open.v1",
        "partition": "final",
        "source_commit": "a".repeat(40),
        "observed_wall_unix_ns": 1,
        "evidence_invalid_until_complete_report": true,
        "verdict_until_complete_report": "SUMMARY_ZOOM_EVIDENCE_INVALID",
    });
    super::super::audit::write_private(
        &std::fs::File::open(&root.0).expect("private directory fd"),
        "campaign-open.json",
        &serde_json::to_vec(&opening).expect("metadata-only marker"),
    )
    .expect("persist opening marker");
    // partition-summary.json intentionally does not exist: reading it would
    // return a file error rather than this expected partition denial.
    let result = super::report(&root.0, super::super::cases::Partition::Selection, &|| {
        panic!("the physical clock must not be sampled")
    });
    assert_eq!(
        result.err().expect("FINAL marker denied before report I/O"),
        "partition name differs from preregistration",
    );
    // Even if a marker is mislabeled selection, the report's small partition
    // header rejects FINAL before deserializing its poisoned outcome fields.
    std::fs::remove_file(root.0.join("campaign-open.json")).expect("replace only fixture marker");
    opening["partition"] = serde_json::json!("selection");
    let directory = std::fs::File::open(&root.0).expect("private directory fd");
    super::super::audit::write_private(
        &directory,
        "campaign-open.json",
        &serde_json::to_vec(&opening).expect("metadata-only selection marker"),
    )
    .expect("persist mislabeled fixture marker");
    super::super::audit::write_private(
        &directory, "partition-summary.json",
        br#"{"partition":"final","source_commit":null,"rows":[{"exact":true,"safety_pass":{"poison":"synthetic"},"answer_sha256":["synthetic"]}]}"#,
    ).expect("persist synthetic FINAL report");
    let result = super::report(&root.0, super::super::cases::Partition::Selection, &|| {
        panic!("the physical clock must not be sampled")
    });
    assert_eq!(
        result
            .err()
            .expect("FINAL header denied before deserializing outcome fields"),
        "partition name differs from preregistration",
    );
}
