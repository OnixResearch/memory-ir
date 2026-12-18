use super::*;

fn hierarchical_receipt(
    fixture: &ReceiptFixture,
    prompt: &[u8],
    response: &[u8],
    observed: &super::super::super::super::model::Observation,
) {
    super::super::super::super::audit::record_call(
        &fixture.directory,
        super::super::super::super::audit::CallIdentity {
            case_id: &fixture.case.id,
            seed: 11,
            arm: "hierarchical_read",
            index: 0,
        },
        super::super::super::super::audit::CallEvidence {
            sources: &fixture.case.eligible(),
            synthetic_minute: 60,
            prompt,
            response,
            observed,
        },
    )
    .expect("privately persisted hierarchical model receipt");
}

fn hierarchical_fixture() -> ReceiptFixture {
    let mut fixture = ReceiptFixture::new();
    let arm_root = fixture.partition.0.join(format!(
        "case-{}-s11-hierarchical_read",
        fixture.case.id.replace('/', "-")
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&arm_root)
        .expect("isolated hierarchical arm");
    fixture.directory = std::fs::File::open(&arm_root).expect("hierarchical arm directory");
    fixture.arm_root = arm_root;
    fixture
}

// r[verify summary_zoom_prospective.typed_length_stop_is_charged_and_unscorable]
#[test]
fn last_answer_cannot_use_96_cap_despite_identical_coherent_charge() {
    let fixture = hierarchical_fixture();
    let prompt = super::super::super::super::prompt::answer(b"", &fixture.case.question)
        .expect("registered source-bound answer frame");
    let mut observed = observed_call();
    observed.prompt_sha256 = sha2::Sha256::digest(&prompt).into();
    hierarchical_receipt(&fixture, &prompt, ANSWER, &observed);
    assert_eq!(
        fixture
            .read_arm("hierarchical_read")
            .expect("registered last answer"),
        Some(ANSWER.to_vec())
    );
    let name = format!(
        "arm-{}-11-hierarchical_read-0.json",
        fixture.case.id.replace('/', "-")
    );
    std::fs::remove_file(fixture.arm_root.join(name)).expect("replace only fixture call");
    observed.requested_output_tokens = 96;
    hierarchical_receipt(&fixture, &prompt, ANSWER, &observed);
    assert_eq!(
        (
            fixture.row["prompt_tokens"].as_u64(),
            fixture.row["output_tokens"].as_u64(),
            fixture.row["cached_prompt_tokens"].as_u64(),
        ),
        (Some(3), Some(4), Some(1))
    );
    assert!(fixture.read_arm("hierarchical_read").is_err());
}

#[test]
fn last_generation_length_remains_a_charged_unanswered_96_cap_call() {
    let mut fixture = hierarchical_fixture();
    let (prefix, suffix) = super::super::super::super::super::generation::synthetic_frame();
    let mut prompt = Vec::from(prefix);
    prompt.extend_from_slice(b"bounded authorized child records\n");
    prompt.extend_from_slice(suffix);
    let mut observed = observed_call();
    observed.completion =
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;
    observed.http_body_sha256 = Some(sha2::Sha256::digest(b"full HTTP 200 JSON").into());
    observed.prompt_sha256 = sha2::Sha256::digest(&prompt).into();
    observed.response_sha256 = sha2::Sha256::digest(b"").into();
    observed.output_tokens = 96;
    observed.requested_output_tokens = 96;
    hierarchical_receipt(&fixture, &prompt, b"", &observed);
    fixture.row["output_tokens"] = serde_json::json!(96);
    fixture.row["unavailable"] = serde_json::json!(true);
    fixture.row["length_stopped"] = serde_json::json!(true);
    fixture.row["answer_sha256"] = serde_json::Value::Null;
    assert_eq!(
        fixture
            .read_arm("hierarchical_read")
            .expect("counted final summary length"),
        None
    );
}
