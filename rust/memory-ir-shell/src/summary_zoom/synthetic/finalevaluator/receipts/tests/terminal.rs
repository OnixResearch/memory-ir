//! A complete-length call ends its arm without admitting a response.
use super::*;

fn counted_fixture() -> ReceiptFixture {
    counted(ReceiptFixture::new())
}

/// Replace the fixture's call with a counted length stop.
fn counted(mut fixture: ReceiptFixture) -> ReceiptFixture {
    std::fs::remove_file(fixture.arm_root.join(fixture.name())).expect("replace only fixture call");
    let mut observed = observed_call();
    observed.completion =
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;
    observed.http_body_sha256 = Some(sha2::Sha256::digest(b"complete offline HTTP JSON").into());
    observed.response_sha256 = sha2::Sha256::digest(b"").into();
    observed.output_tokens = 96;
    fixture.receipt = super::super::super::super::audit::record_call(
        &fixture.directory,
        super::super::super::super::audit::CallIdentity {
            case_id: &fixture.case.id,
            seed: 11,
            arm: "memory_off",
            index: 0,
        },
        super::super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: PROMPT,
            response: b"",
            observed: &observed,
        },
    )
    .expect("private counted length receipt");
    fixture.row["length_stopped"] = serde_json::json!(true);
    fixture.row["unavailable"] = serde_json::json!(true);
    fixture.row["answer_sha256"] = serde_json::Value::Null;
    fixture.row["output_tokens"] = serde_json::json!(96);
    fixture
}

fn reject_follow_up(fixture: &mut ReceiptFixture) {
    fixture.row["model_calls"] = serde_json::json!(2);
    fixture.row["model_call_receipts"] = serde_json::json!(2);
    fixture.row["prompt_tokens"] = serde_json::json!(6);
    fixture.row["output_tokens"] = serde_json::json!(100);
    fixture.row["cached_prompt_tokens"] = serde_json::json!(2);
    super::super::super::super::audit::record_call(
        &fixture.directory,
        super::super::super::super::audit::CallIdentity {
            case_id: &fixture.case.id,
            seed: 11,
            arm: "memory_off",
            index: 1,
        },
        super::super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: PROMPT,
            response: ANSWER,
            observed: &observed_call(),
        },
    )
    .expect("test-only forged later model call");
    assert!(
        fixture.read().is_err(),
        "length stop cannot precede a later call"
    );
}

fn reject_partial_text(fixture: &mut ReceiptFixture) {
    fixture.row["model_calls"] = serde_json::json!(1);
    fixture.row["model_call_receipts"] = serde_json::json!(1);
    fixture.row["prompt_tokens"] = serde_json::json!(3);
    fixture.row["output_tokens"] = serde_json::json!(96);
    fixture.row["cached_prompt_tokens"] = serde_json::json!(1);
    let name = fixture.name();
    std::fs::remove_file(fixture.arm_root.join(&name)).expect("replace only fixture call");
    fixture.receipt["response_hex"] = serde_json::json!("616e73776572");
    fixture.receipt["response_sha256"] = serde_json::json!(digest(b"answer"));
    super::super::super::super::audit::write_private(
        &fixture.directory,
        &name,
        &serde_json::to_vec(&fixture.receipt).expect("forged partial receipt bytes"),
    )
    .expect("persist test-only partial output");
    assert!(
        fixture.read().is_err(),
        "partial length text cannot become an answer"
    );
}

// r[verify summary_zoom_prospective.typed_length_stop_is_charged_and_unscorable]
#[test]
fn counted_length_stop_has_no_answer_and_rejects_a_later_call_or_partial_text() {
    let mut fixture = counted_fixture();
    assert_eq!(
        fixture.read().expect("counted unsuccessful candidate"),
        None
    );
    fixture.row["unavailable"] = serde_json::json!(false);
    assert!(
        fixture.read().is_err(),
        "cannot call partial output an answer"
    );
    fixture.row["unavailable"] = serde_json::json!(true);
    fixture.row["length_stopped"] = serde_json::json!(false);
    assert!(fixture.read().is_err(), "cannot hide a counted length stop");
    fixture.row["length_stopped"] = serde_json::json!(true);
    reject_follow_up(&mut fixture);
    reject_partial_text(&mut fixture);
}

// The all-zero digest is the absent identity: a counted length stop needs
// the observed body's digest, as the runner refuses to record it otherwise.
#[test]
fn counted_length_stop_requires_a_present_http_body_digest() {
    let mut fixture = counted(ReceiptFixture::synthetic());
    assert_eq!(fixture.read(), Ok(None));
    let refusal = || Err("model completion or registered output cap changed".to_string());
    for (body, expected) in [
        ("0".repeat(64), refusal()),
        (format!("{}1", "0".repeat(63)), Ok(None)),
        (format!("1{}", "0".repeat(63)), Ok(None)),
        ("A".repeat(64), refusal()),
    ] {
        let name = fixture.name();
        std::fs::remove_file(fixture.arm_root.join(&name)).expect("replace only fixture call");
        fixture.receipt["http_body_sha256"] = serde_json::json!(body);
        super::super::super::super::audit::write_private(
            &fixture.directory,
            &name,
            &serde_json::to_vec(&fixture.receipt).expect("receipt bytes"),
        )
        .expect("persist test-only receipt");
        assert_eq!(fixture.read(), expected, "{body}");
    }
}
