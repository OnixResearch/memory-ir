//! Blind custody of a fully counted but non-admitted synthetic model response.
use sha2::Digest;
use std::os::unix::fs::DirBuilderExt;

// r[verify summary_zoom_prospective.typed_length_stop_is_charged_and_unscorable]
#[test]
fn unopened_final_accepts_complete_charged_length_receipt_without_opening_outcome() {
    let mut fixture = super::super::tests::Fixture::new(false);
    let call_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let dir = std::fs::File::open(&call_root).expect("fixture arm descriptor");
    let mut observed = super::super::tests::call_observation();
    observed.completion =
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;
    observed.http_body_sha256 = Some(sha2::Sha256::digest(b"complete offline HTTP JSON").into());
    observed.response_sha256 = sha2::Sha256::digest(b"").into();
    observed.output_tokens = 96;
    super::super::super::audit::record_call(
        &dir,
        super::super::super::audit::CallIdentity {
            case_id: "fixture-0-0",
            seed: 11,
            arm: "memory_off",
            index: 0,
        },
        super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: super::super::tests::PROMPT,
            response: b"",
            observed: &observed,
        },
    )
    .expect("genuine privately persisted counted length stop");
    fixture.replace_row(0, |row| {
        row["model_calls"] = serde_json::json!(1);
        row["model_call_receipts"] = serde_json::json!(1);
        row["prompt_tokens"] = serde_json::json!(3);
        row["output_tokens"] = serde_json::json!(96);
        row["cached_prompt_tokens"] = serde_json::json!(1);
        row["length_stopped"] = serde_json::json!(true);
    });
    let (entries, charged_tokens, _) = fixture
        .read()
        .expect("108 unopened rows, one charged length stop");
    assert_eq!((entries.len(), charged_tokens), (108, 99));
    assert_eq!(entries[0].call_receipt_sha256.len(), 1);

    let name = "arm-fixture-0-0-11-memory_off-0.json";
    let bytes = super::super::super::finalgate::read_private(&call_root, name)
        .expect("test-owned private receipt");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&bytes).expect("test-owned receipt JSON");
    std::fs::remove_file(call_root.join(name)).expect("replace only test-owned receipt");
    receipt["requested_output_tokens"] = serde_json::json!(129);
    super::super::super::audit::write_private(
        &dir,
        name,
        &serde_json::to_vec(&receipt).expect("test-owned tamper bytes"),
    )
    .expect("persist over-cap test receipt");
    assert!(
        fixture.read().is_err(),
        "an unopened final cannot seal a length receipt claiming an unregistered cap"
    );
}

fn hierarchical_row(fixture: &super::super::tests::Fixture) -> usize {
    fixture
        .rows
        .iter()
        .position(|row| row["arm"] == "hierarchical_read")
        .expect("scheduled hierarchical row")
}

fn persist_hierarchical_call(
    fixture: &super::super::tests::Fixture,
    index: usize,
    prompt: &[u8],
    response: &[u8],
    observed: &super::super::super::model::Observation,
) -> std::path::PathBuf {
    let row = &fixture.rows[index];
    let case = row["case"].as_str().expect("row case");
    let seed = row["seed"].as_u64().expect("row seed");
    let root = fixture
        .root
        .join(format!("case-{case}-s{seed}-hierarchical_read"));
    if !root.exists() {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("test-only hierarchical root");
    }
    let directory = std::fs::File::open(&root).expect("test-only call descriptor");
    super::super::super::audit::record_call(
        &directory,
        super::super::super::audit::CallIdentity {
            case_id: case,
            seed,
            arm: "hierarchical_read",
            index: 0,
        },
        super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt,
            response,
            observed,
        },
    )
    .expect("persist actual source-bound receipt");
    root
}

#[test]
fn full_108_row_seal_rejects_forged_96_cap_last_answer_with_coherent_costs() {
    let mut fixture = super::super::tests::Fixture::new(false);
    let index = hierarchical_row(&fixture);
    let prompt = super::super::super::prompt::answer(b"", "What changed?\n")
        .expect("source-bound final answer frame");
    let mut observed = super::super::tests::call_observation();
    observed.prompt_sha256 = sha2::Sha256::digest(&prompt).into();
    let call_root = persist_hierarchical_call(
        &fixture,
        index,
        &prompt,
        super::super::tests::RESPONSE,
        &observed,
    );
    fixture.replace_row(index, |row| {
        row["model_calls"] = serde_json::json!(1);
        row["model_call_receipts"] = serde_json::json!(1);
        row["prompt_tokens"] = serde_json::json!(3);
        row["output_tokens"] = serde_json::json!(4);
        row["cached_prompt_tokens"] = serde_json::json!(1);
        row["unavailable"] = serde_json::json!(false);
        row["answer_sha256"] =
            serde_json::json!(super::super::digest(super::super::tests::RESPONSE));
    });
    assert_eq!(fixture.read().expect("exact 108-row blind seal").1, 7);
    let row = &fixture.rows[index];
    let name = format!(
        "arm-{}-{}-hierarchical_read-0.json",
        row["case"].as_str().expect("row case"),
        row["seed"].as_u64().expect("row seed")
    );
    std::fs::remove_file(call_root.join(name)).expect("replace only test-owned receipt");
    observed.requested_output_tokens = 96;
    persist_hierarchical_call(
        &fixture,
        index,
        &prompt,
        super::super::tests::RESPONSE,
        &observed,
    );
    assert!(
        fixture.read().is_err(),
        "forged answer cap cannot be blind-sealed"
    );
    println!(
        "MODEL_FREE_PREFINAL exact_rows=108 hierarchical_last_answer_cap=128 accepted=true forged_cap=96 rejected=true charged_tokens=7"
    );
}

#[test]
fn full_108_row_seal_retains_last_length_at_96_with_zero_components() {
    let mut fixture = super::super::tests::Fixture::new(false);
    let index = hierarchical_row(&fixture);
    let (prefix, suffix) = super::super::super::super::generation::synthetic_frame();
    let mut prompt = Vec::from(prefix);
    prompt.extend_from_slice(b"bounded authorized child records\n");
    prompt.extend_from_slice(suffix);
    let mut observed = super::super::tests::call_observation();
    observed.completion =
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;
    observed.http_body_sha256 = Some(sha2::Sha256::digest(b"complete HTTP200 JSON").into());
    observed.prompt_sha256 = sha2::Sha256::digest(&prompt).into();
    observed.response_sha256 = sha2::Sha256::digest(b"").into();
    observed.output_tokens = 96;
    observed.requested_output_tokens = 96;
    observed.prompt_duration_ns = 0;
    observed.output_duration_ns = 0;
    persist_hierarchical_call(&fixture, index, &prompt, b"", &observed);
    fixture.replace_row(index, |row| {
        row["model_calls"] = serde_json::json!(1);
        row["model_call_receipts"] = serde_json::json!(1);
        row["prompt_tokens"] = serde_json::json!(3);
        row["output_tokens"] = serde_json::json!(96);
        row["cached_prompt_tokens"] = serde_json::json!(1);
        row["length_stopped"] = serde_json::json!(true);
    });
    assert_eq!(
        fixture.read().expect("fully charged last summary length").1,
        99
    );
}

fn persist_baseline_call(fixture: &super::super::tests::Fixture, arm: &str, index: u8) {
    let call_root = fixture.root.join(format!("case-fixture-0-0-s11-{arm}"));
    super::super::super::audit::record_call(
        &std::fs::File::open(&call_root).expect("fixture arm descriptor"),
        super::super::super::audit::CallIdentity {
            case_id: "fixture-0-0",
            seed: 11,
            arm,
            index,
        },
        super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: super::super::tests::PROMPT,
            response: super::super::tests::RESPONSE,
            observed: &super::super::tests::call_observation(),
        },
    )
    .expect("complete charged baseline call");
}

fn charge_calls(fixture: &mut super::super::tests::Fixture, index: usize, calls: u64) {
    fixture.replace_row(index, |row| {
        for (key, total) in [
            ("model_calls", calls),
            ("model_call_receipts", calls),
            ("prompt_tokens", 3 * calls),
            ("output_tokens", 4 * calls),
            ("cached_prompt_tokens", calls),
        ] {
            row[key] = serde_json::json!(total);
        }
        row["unavailable"] = serde_json::json!(false);
        row["answer_sha256"] =
            serde_json::json!(super::super::digest(super::super::tests::RESPONSE));
    });
}

#[test]
fn full_108_row_seal_refuses_a_second_matched_baseline_call() {
    for (index, arm) in [(0, "memory_off"), (1, "raw_source")] {
        let mut fixture = super::super::tests::Fixture::new(false);
        assert_eq!(fixture.rows[index]["arm"], arm);
        persist_baseline_call(&fixture, arm, 0);
        charge_calls(&mut fixture, index, 1);
        assert_eq!(fixture.read().map(|(_, charged, _)| charged), Ok(7));
        persist_baseline_call(&fixture, arm, 1);
        charge_calls(&mut fixture, index, 2);
        assert_eq!(
            fixture.read().map(|(_, charged, _)| charged),
            Err("FINAL model-call identity, digest envelope, or chronology changed".to_string()),
            "{arm}: a second answer call is a retry"
        );
    }
}

// The all-zero digest is the absent identity: a counted length stop needs
// the observed body's digest, as the runner refuses to record it otherwise.
#[test]
fn full_108_row_seal_refuses_a_length_stop_without_a_body_digest() {
    let mut fixture = super::super::tests::Fixture::new(false);
    let call_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let dir = std::fs::File::open(&call_root).expect("fixture arm descriptor");
    let mut observed = super::super::tests::call_observation();
    observed.completion =
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;
    observed.http_body_sha256 = Some(sha2::Sha256::digest(b"complete offline HTTP JSON").into());
    observed.response_sha256 = sha2::Sha256::digest(b"").into();
    observed.output_tokens = 96;
    let mut receipt = super::super::super::audit::record_call(
        &dir,
        super::super::super::audit::CallIdentity {
            case_id: "fixture-0-0",
            seed: 11,
            arm: "memory_off",
            index: 0,
        },
        super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: super::super::tests::PROMPT,
            response: b"",
            observed: &observed,
        },
    )
    .expect("genuine privately persisted counted length stop");
    fixture.replace_row(0, |row| {
        row["model_calls"] = serde_json::json!(1);
        row["model_call_receipts"] = serde_json::json!(1);
        row["prompt_tokens"] = serde_json::json!(3);
        row["output_tokens"] = serde_json::json!(96);
        row["cached_prompt_tokens"] = serde_json::json!(1);
        row["length_stopped"] = serde_json::json!(true);
    });
    assert_eq!(fixture.read().map(|(_, charged, _)| charged), Ok(99));
    let refusal =
        || Err("FINAL model-call identity, digest envelope, or chronology changed".to_string());
    let name = "arm-fixture-0-0-11-memory_off-0.json";
    for (body, expected) in [
        ("0".repeat(64), refusal()),
        (format!("{}1", "0".repeat(63)), Ok(99)),
        (format!("1{}", "0".repeat(63)), Ok(99)),
    ] {
        std::fs::remove_file(call_root.join(name)).expect("replace only test-owned receipt");
        receipt["http_body_sha256"] = serde_json::json!(body);
        super::super::super::audit::write_private(
            &dir,
            name,
            &serde_json::to_vec(&receipt).expect("test-owned receipt bytes"),
        )
        .expect("persist test-owned receipt");
        assert_eq!(
            fixture.read().map(|(_, charged, _)| charged),
            expected,
            "{body}"
        );
    }
}

// The runner never records a stop that returned no output.
#[test]
fn full_108_row_seal_refuses_a_stop_with_an_empty_response() {
    let fixture = super::super::tests::Fixture::new(true);
    let call_root = fixture.root.join("case-fixture-0-0-s11-memory_off");
    let dir = std::fs::File::open(&call_root).expect("fixture arm descriptor");
    let name = "arm-fixture-0-0-11-memory_off-0.json";
    let genuine: serde_json::Value = serde_json::from_slice(
        &super::super::super::finalgate::read_private(&call_root, name)
            .expect("fixture call receipt"),
    )
    .expect("fixture receipt JSON");
    assert_eq!(fixture.read().map(|(_, charged, _)| charged), Ok(7));
    let refusal =
        || Err("FINAL model-call identity, digest envelope, or chronology changed".to_string());
    for (response, response_hex, expected) in [(&b""[..], "", refusal()), (&b"x"[..], "78", Ok(7))]
    {
        std::fs::remove_file(call_root.join(name)).expect("replace only the fixture receipt");
        let mut receipt = genuine.clone();
        receipt["response_hex"] = serde_json::json!(response_hex);
        receipt["response_sha256"] = serde_json::json!(super::super::digest(response));
        super::super::super::audit::write_private(
            &dir,
            name,
            &serde_json::to_vec(&receipt).expect("receipt bytes"),
        )
        .expect("persist test-only receipt");
        assert_eq!(
            fixture.read().map(|(_, charged, _)| charged),
            expected,
            "response {response_hex:?}"
        );
    }
}
