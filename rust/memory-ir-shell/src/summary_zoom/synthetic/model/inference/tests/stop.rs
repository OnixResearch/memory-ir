//! Fake resident one-arm stop and distinct next-arm model-call boundaries.
use super::*;
use std::os::unix::fs::DirBuilderExt;

fn length_wire(input: &[u8]) -> serde_json::Value {
    serde_json::json!({
        "schema": PROTOCOL,
        "kind": "result",
        "observation": {
            "text_hex": "",
            "completion": "length",
            "http_body_sha256": encode_hex(&digest(b"complete fake HTTP body")),
            "prompt_tokens": 9,
            "output_tokens": 96,
            "cached_prompt_tokens": 1,
            "total_duration_ns": 2,
            "load_duration_ns": 0,
            "prompt_duration_ns": 1,
            "output_duration_ns": 1,
            "model": MODEL,
            "revision_sha256": REVISION_HEX,
            "executable_sha256": EXECUTABLE_HEX,
            "manifest_sha256": MANIFEST_HEX,
            "listener_pid": 0,
            "listener_port": 0,
            "prompt_sha256": encode_hex(&digest(input)),
            "response_sha256": encode_hex(&digest(b"")),
            "call_started_wall_unix_ns": 1,
            "call_completed_wall_unix_ns": 2,
            "attempts": 1,
        },
    })
}

// r[verify summary_zoom_prospective.typed_length_no_partial_and_no_arm_retry]
#[test]
fn typed_length_stops_one_arm_but_permits_a_distinct_next_arm() {
    let root = std::env::temp_dir().join(format!(
        "summary-zoom-typed-length-{}-{}",
        std::process::id(),
        super::super::super::super::clock::wall_unix_ns().expect("clock"),
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("new private root");
    let attempts = root.join("attempt-count");
    let input = b"offline invented toy";
    let wire = serde_json::to_string(&length_wire(input)).expect("typed complete-length wire");
    let mut resident = fake_resident(&attempts, &wire);
    for _ in 0..2 {
        assert!(matches!(
            <Resident as ModelPort>::infer(&mut resident, input, REVISION, decoding(11, 96), 256),
            Err(Error::Binding)
        ));
    }
    assert_eq!(std::fs::read(&attempts).expect("first arm call"), b"x");
    assert!(resident.failed_attempt().is_none());
    assert_eq!(resident.observations.len(), 1);
    assert_eq!(resident.observations[0].output_tokens, 96);
    assert_eq!(resident.call_bytes[0].1, b"");
    resident
        .begin_arm()
        .expect("different scheduled arm may begin");
    assert!(matches!(
        <Resident as ModelPort>::infer(&mut resident, input, REVISION, decoding(11, 96), 256),
        Err(Error::Binding)
    ));
    assert_eq!(
        std::fs::read(&attempts).expect("two scheduled arm calls"),
        b"xy"
    );
    assert_eq!(resident.observations.len(), 2);
    assert!(
        resident
            .call_bytes
            .iter()
            .all(|(_, output)| output.is_empty())
    );
    drop(resident);

    let mut forged = length_wire(input);
    forged["observation"]["output_tokens"] = serde_json::json!(97);
    let error_attempts = root.join("over-cap-attempt-count");
    let mut invalid = fake_resident(
        &error_attempts,
        &serde_json::to_string(&forged).expect("over-cap wire"),
    );
    assert!(matches!(
        <Resident as ModelPort>::infer(&mut invalid, input, REVISION, decoding(11, 96), 256),
        Err(Error::Binding)
    ));
    assert!(invalid.failed_attempt().is_some());
    assert!(invalid.observations.is_empty());
    assert_eq!(
        std::fs::read(&error_attempts).expect("one invalid attempted call"),
        b"x"
    );
    drop(invalid);
    std::fs::remove_dir_all(root).expect("remove only this test's private root");
}
