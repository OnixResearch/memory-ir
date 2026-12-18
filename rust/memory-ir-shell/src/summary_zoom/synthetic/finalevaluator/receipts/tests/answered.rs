//! Answer calls: a completed one is the answer its arm reports, and a
//! matched baseline makes exactly one.
use super::*;

fn arm_root(fixture: &ReceiptFixture, arm: &str) -> std::path::PathBuf {
    let root = fixture
        .partition
        .0
        .join(format!("case-{}-s11-{arm}", fixture.case.id));
    if !root.exists() {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("private test arm");
    }
    root
}

/// Persist one charged stop call the way the runner records it.
fn record_stop(fixture: &ReceiptFixture, arm: &str, index: u8, prompt: &[u8], cap: u32) {
    let mut observed = observed_call();
    observed.prompt_sha256 = sha2::Sha256::digest(prompt).into();
    observed.requested_output_tokens = cap;
    let sources = if arm == "memory_off" {
        Vec::new()
    } else {
        fixture.case.eligible()
    };
    super::super::super::super::audit::record_call(
        &std::fs::File::open(arm_root(fixture, arm)).expect("test arm descriptor"),
        super::super::super::super::audit::CallIdentity {
            case_id: &fixture.case.id,
            seed: 11,
            arm,
            index,
        },
        super::super::super::super::audit::CallEvidence {
            sources: &sources,
            synthetic_minute: 60,
            prompt,
            response: ANSWER,
            observed: &observed,
        },
    )
    .expect("privately persisted stop call");
}

#[test]
fn unavailable_row_cannot_hide_a_completed_answer_call() {
    let mut fixture = ReceiptFixture::synthetic();
    assert_eq!(fixture.read(), Ok(Some(ANSWER.to_vec())));
    fixture.row["unavailable"] = serde_json::json!(true);
    fixture.row["answer_sha256"] = serde_json::Value::Null;
    let refusal = || Err("unavailable arm completed an answer call".to_string());
    assert_eq!(fixture.read(), refusal());
    record_stop(&fixture, "raw_source", 0, PROMPT, 128);
    assert_eq!(fixture.read_arm("raw_source"), refusal());
    // A completed summary merge before a hierarchy became unavailable, as
    // in a stale or denied control, stays a charged unanswered call.
    let (prefix, suffix) = super::super::super::super::super::generation::synthetic_frame();
    let mut summary = Vec::from(prefix);
    summary.extend_from_slice(b"bounded authorized child records\n");
    summary.extend_from_slice(suffix);
    record_stop(&fixture, "hierarchical_read", 0, &summary, 96);
    assert_eq!(fixture.read_arm("hierarchical_read"), Ok(None));
    let name = format!("arm-{}-11-hierarchical_read-0.json", fixture.case.id);
    std::fs::remove_file(arm_root(&fixture, "hierarchical_read").join(name))
        .expect("replace only the test summary call");
    let answer = super::super::super::super::prompt::answer(b"", "What changed?\n")
        .expect("source-bound answer frame");
    record_stop(&fixture, "hierarchical_read", 0, &answer, 128);
    assert_eq!(fixture.read_arm("hierarchical_read"), refusal());
    fixture.row["unavailable"] = serde_json::json!(false);
    fixture.row["answer_sha256"] = serde_json::json!(digest(ANSWER));
    assert_eq!(
        fixture.read_arm("hierarchical_read"),
        Ok(Some(ANSWER.to_vec()))
    );
}

#[test]
fn matched_baseline_cannot_retry_its_answer_call() {
    let mut fixture = ReceiptFixture::synthetic();
    record_stop(&fixture, "raw_source", 0, PROMPT, 128);
    for arm in ["memory_off", "raw_source"] {
        fixture.row = charged_row();
        assert_eq!(fixture.read_calls(arm, 1), Ok(Some(ANSWER.to_vec())));
        record_stop(&fixture, arm, 1, PROMPT, 128);
        for (key, total) in [
            ("model_calls", 2),
            ("model_call_receipts", 2),
            ("prompt_tokens", 6),
            ("output_tokens", 8),
            ("cached_prompt_tokens", 2),
        ] {
            fixture.row[key] = serde_json::json!(total);
        }
        assert_eq!(
            fixture.read_calls(arm, 2),
            Err("model completion or registered output cap changed".to_string()),
            "{arm}: a second answer call is a retry"
        );
    }
}
