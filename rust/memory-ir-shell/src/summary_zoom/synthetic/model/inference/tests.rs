use super::*;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
#[path = "tests/stop.rs"]
mod stop;

fn error_wire() -> serde_json::Value {
    serde_json::json!({
        "schema": PROTOCOL,
        "kind": "error",
        "attempt_started_wall_unix_ns": 1,
        "attempt_failed_wall_unix_ns": 2,
        "failure_phase": "receive_headers",
        "failure_category": "http_status",
        "http_status": 503,
        "os_errno": null,
        "elapsed_monotonic_ns": 1,
        "elapsed_capped": false,
    })
}

fn accepts(value: &serde_json::Value) -> bool {
    let bytes = serde_json::to_vec(value).expect("synthetic wire");
    serde_json::from_slice::<super::super::diagnostics::Reply<'_>>(&bytes).is_ok_and(|reply| {
        reply.kind == "error" && super::super::diagnostics::validate_failure(&bytes).is_ok()
    })
}

// r[verify summary_zoom_model_diagnostics.classification.unexpected_cause_or_excessive_duration]
#[test]
fn only_the_exact_bounded_v3_failure_diagnostic_is_admitted() {
    let valid = error_wire();
    assert!(accepts(&valid));
    for (field, value) in [
        ("failure_phase", serde_json::json!("prompt_dump")),
        (
            "failure_category",
            serde_json::json!("HTTP 503: leaked body"),
        ),
        ("http_status", serde_json::json!(99)),
        ("http_status", serde_json::json!(600)),
        ("os_errno", serde_json::json!(0)),
        ("os_errno", serde_json::json!(4096)),
        (
            "elapsed_monotonic_ns",
            serde_json::json!(120_000_000_001_u64),
        ),
        ("elapsed_capped", serde_json::json!(true)),
        ("attempt_started_wall_unix_ns", serde_json::json!(3)),
    ] {
        let mut changed = valid.clone();
        changed[field] = value;
        assert!(!accepts(&changed), "accepted malformed {field}");
    }
    for field in [
        "attempt_started_wall_unix_ns",
        "failure_phase",
        "failure_category",
        "http_status",
        "os_errno",
    ] {
        let mut changed = valid.clone();
        changed.as_object_mut().expect("wire object").remove(field);
        assert!(!accepts(&changed), "accepted absent {field}");
    }
    for field in ["exception_text", "prompt_hex", "response_hex", "url"] {
        let mut changed = valid.clone();
        changed[field] = serde_json::json!("not for the wire");
        assert!(!accepts(&changed), "accepted extra {field}");
    }
    let mut capped = valid.clone();
    capped["elapsed_monotonic_ns"] = serde_json::json!(120_000_000_000_u64);
    capped["elapsed_capped"] = serde_json::json!(true);
    assert!(accepts(&capped));
}

// r[verify summary_zoom_model_diagnostics.classification.connect_fails_before_request]
#[test]
fn refused_connection_cannot_claim_an_observed_http_response() {
    let mut refused = error_wire();
    refused["failure_phase"] = serde_json::json!("connect");
    refused["failure_category"] = serde_json::json!("connection_refused");
    refused["attempt_started_wall_unix_ns"] = serde_json::Value::Null;
    refused["http_status"] = serde_json::Value::Null;
    refused["os_errno"] = serde_json::json!(111);
    assert!(accepts(&refused));
    refused["http_status"] = serde_json::json!(503);
    assert!(!accepts(&refused));
    refused["http_status"] = serde_json::Value::Null;
    refused["attempt_started_wall_unix_ns"] = serde_json::json!(1);
    assert!(!accepts(&refused));

    let mut post_reply = error_wire();
    post_reply["failure_phase"] = serde_json::json!("validate_response");
    post_reply["failure_category"] = serde_json::json!("connection_refused");
    post_reply["http_status"] = serde_json::json!(200);
    post_reply["os_errno"] = serde_json::json!(111);
    assert!(!accepts(&post_reply));
    post_reply["failure_category"] = serde_json::json!("transport_error");
    assert!(accepts(&post_reply));
}

fn fake_resident(attempts: &std::path::Path, wire: &str) -> Resident {
    let mut child = std::process::Command::new("sh")
        .arg("-c")
        .arg(
            "IFS= read -r _line; printf x >> \"$1\"; printf '%s\\n' \"$2\"; \
             IFS= read -r _line; printf y >> \"$1\"; printf '%s\\n' \"$2\"",
        )
        .arg("sh")
        .arg(attempts)
        .arg(wire)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .expect("model-free fake sidecar");
    let stdin = child.stdin.take().expect("fake stdin");
    let stdout = child.stdout.take().expect("fake stdout");
    Resident {
        child,
        stdin: Some(stdin),
        stdout: Some(std::io::BufReader::new(stdout)),
        listener_pid: 0,
        listener_port: ListenerPort(0),
        observations: Vec::new(),
        call_bytes: Vec::new(),
        failed_attempt: None,
        sidecar_error_line: None,
        arm_stopped: false,
        usable: true,
        terminated_group: false,
    }
}

fn check_private_failure(root: &std::path::Path, input: &[u8], exact_error: &[u8]) {
    let directory = std::fs::File::open(root).expect("private directory");
    crate::summary_zoom::synthetic::audit::record_failed_attempt(
        &directory,
        crate::summary_zoom::synthetic::audit::CallIdentity {
            case_id: "offline_invented",
            seed: 11,
            arm: "memory_off",
            index: 0,
        },
        input,
        Some(exact_error),
    )
    .expect("private no-retry failed receipt");
    let receipt = root.join("failed-offline_invented-11-memory_off-0.json");
    let mode = std::fs::metadata(&receipt)
        .expect("restricted receipt")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    let retained: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&receipt).expect("private exact bytes"))
            .expect("private JSON");
    assert_eq!(
        retained["schema"],
        "neural-stream.summary-zoom-failed-model-attempt.v2"
    );
    assert!(retained["observed_tokens"].is_null());
    assert_eq!(retained["sidecar_error_hex"], encode_hex(exact_error));
}

// r[verify summary_zoom_model_diagnostics.transport.failed_request_is_not_retried_and_private_usage_is_unknown]
#[test]
fn one_failed_fake_sidecar_attempt_stays_unknown_and_private() {
    let root = std::env::temp_dir().join(format!(
        "summary-zoom-diagnostic-{}-{}",
        std::process::id(),
        super::super::super::clock::wall_unix_ns().expect("clock"),
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("new private root");
    let attempts = root.join("attempt-count");
    let wire = serde_json::to_string(&error_wire()).expect("synthetic v3 error");
    let mut resident = fake_resident(&attempts, &wire);
    let input = b"offline invented toy";
    for _ in 0..2 {
        assert!(matches!(
            <Resident as ModelPort>::infer(&mut resident, input, REVISION, decoding(11, 96), 256),
            Err(Error::Binding)
        ));
    }
    assert_eq!(std::fs::read(&attempts).expect("attempt count"), b"x");
    assert_eq!(resident.observations.len(), 0);
    let failure = resident
        .failed_attempt()
        .expect("restricted failed attempt");
    assert_eq!(failure.input, input);
    let exact_error = failure.sidecar_error_line.as_deref().expect("v3 error");
    check_private_failure(&root, input, exact_error);
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only this test's private root");
}

// r[verify summary_zoom_model_diagnostics.redaction.different_private_failures_reach_the_same_caller]
#[test]
fn distinct_valid_failures_have_one_request_and_the_same_coarse_result() {
    let mut refused = error_wire();
    refused["failure_phase"] = serde_json::json!("connect");
    refused["failure_category"] = serde_json::json!("connection_refused");
    refused["attempt_started_wall_unix_ns"] = serde_json::Value::Null;
    refused["http_status"] = serde_json::Value::Null;
    refused["os_errno"] = serde_json::json!(111);

    let mut invalid = error_wire();
    invalid["failure_phase"] = serde_json::json!("validate_response");
    invalid["failure_category"] = serde_json::json!("invalid_response");
    invalid["http_status"] = serde_json::json!(200);

    let root = std::env::temp_dir().join(format!(
        "summary-zoom-coarse-errors-{}-{}",
        std::process::id(),
        super::super::super::clock::wall_unix_ns().expect("clock"),
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("new private root");
    for (index, (category, envelope)) in [
        ("connection_refused", refused),
        ("invalid_response", invalid),
    ]
    .into_iter()
    .enumerate()
    {
        let attempts = root.join(format!("attempt-count-{index}"));
        let wire = serde_json::to_string(&envelope).expect("synthetic v3 error");
        let mut resident = fake_resident(&attempts, &wire);
        assert!(matches!(
            <Resident as ModelPort>::infer(
                &mut resident,
                b"offline invented toy",
                REVISION,
                decoding(11, 96),
                256,
            ),
            Err(Error::Binding)
        ));
        assert_eq!(std::fs::read(&attempts).expect("one request"), b"x");
        assert!(resident.observations.is_empty());
        assert!(resident.call_bytes.is_empty());
        let restricted = resident.failed_attempt().expect("private failure only");
        let private_line = restricted.sidecar_error_line.as_deref().expect("v3 error");
        let retained: serde_json::Value =
            serde_json::from_slice(private_line).expect("bounded private diagnostic");
        assert_eq!(retained["failure_category"], category);
        assert_eq!(retained, envelope);
        drop(resident);
    }
    std::fs::remove_dir_all(root).expect("remove only this test's private root");
}
