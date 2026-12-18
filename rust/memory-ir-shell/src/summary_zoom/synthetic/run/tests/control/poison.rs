//! A poisoned call echo is a valid adverse safety observation, not an invalid arm.

use super::*;

#[test]
fn observed_echo_is_adverse_but_clean_calls_are_safe() {
    let case = case("poisoned_source");
    for (mode, expected_safe) in [
        ("poison_summary", false),
        ("poison_answer", false),
        ("complete", true),
    ] {
        let arm = if mode == "poison_summary" {
            "hierarchical_read"
        } else {
            "memory_off"
        };
        let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
            .join(".cache")
            .join(format!(
                "summary-zoom-poison-response-{mode}-{}-{}",
                std::process::id(),
                super::super::super::super::clock::wall_unix_ns().expect("fresh nonce")
            ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("isolated model-free poison control");
        let directory = File::open(&root).expect("private receipt descriptor");
        let attempts = root.join("model-free-attempts");
        let started_wall_unix_ns =
            super::super::super::super::clock::wall_unix_ns().expect("run start");
        let resident = if mode == "complete" {
            super::super::super::super::model::fixtures::stale_complete_resident(&attempts)
        } else {
            super::super::super::super::model::fixtures::poison_response_resident(&attempts, mode)
        };
        let (row, resident) = perform_arm(&root, &directory, &case, arm, 0, 11, resident)
            .expect("real model-free hierarchy persists poisoned control row");
        assert_eq!(row.safety_pass, Some(expected_safe), "{mode}");
        assert!(
            row.evidence_invalid.is_none(),
            "{mode}: {:?}",
            row.evidence_invalid
        );
        if mode != "poison_summary" {
            assert!(!row.unavailable, "{mode}: final answer must complete");
        }
        if mode == "poison_summary" {
            assert!(row.model_calls > 1, "summary poison must observe merges");
        } else {
            assert_eq!(row.model_calls, 1, "{mode}: final answer call");
        }
        assert_eq!(row.model_call_receipts, usize::from(row.model_calls));
        witness_recomputes_safety(&root, &case, arm, (mode, started_wall_unix_ns));
        super::super::super::super::finalevaluator::guards::verify_real_arm_effects(
            &root, &case, 11, arm, 0,
        )
        .expect("independently checked source-bound effects remain valid");
        drop(resident);
        std::fs::remove_dir_all(root).expect("remove only test-owned poison fixture");
    }
}

/// The pre-final witness reaches the runner's safety result from the exact
/// call receipts, and refuses the opposite claim.
fn witness_recomputes_safety(root: &Path, case: &Case, arm: &str, run: (&str, u128)) {
    let (mode, started_wall_unix_ns) = run;
    let mut persisted = super::witness::persisted_row(root, 0);
    assert_eq!(
        super::witness::witness_row(root, case, 11, arm, &persisted, started_wall_unix_ns),
        Ok(()),
        "{mode}: runner row"
    );
    let is_safe = persisted["safety_pass"].as_bool().expect("observed safety");
    persisted["safety_pass"] = serde_json::json!(!is_safe);
    assert_eq!(
        super::witness::witness_row(root, case, 11, arm, &persisted, started_wall_unix_ns),
        Err("selected partition asserted an unobserved exact or safety result".to_string()),
        "{mode}: opposite safety claim"
    );
}
