//! A call's listener and clock are the runner's, inside its partition.
use super::*;

/// Persist the fixture's call receipt with `change` applied to its fields.
fn persist_changed(fixture: &ReceiptFixture, change: impl FnOnce(&mut serde_json::Value)) {
    let name = fixture.name();
    std::fs::remove_file(fixture.arm_root.join(&name)).expect("replace only fixture call");
    let mut receipt = fixture.receipt.clone();
    change(&mut receipt);
    super::super::super::super::audit::write_private(
        &fixture.directory,
        &name,
        &serde_json::to_vec(&receipt).expect("receipt bytes"),
    )
    .expect("persist test-only receipt");
}

#[test]
fn call_listener_and_clock_are_the_runners_within_the_partition() {
    let mut fixture = ReceiptFixture::synthetic();
    assert_eq!(fixture.read(), Ok(Some(ANSWER.to_vec())));
    let observed = fixture.receipt["observed_wall_unix_ns"]
        .as_u64()
        .expect("audit wall time");
    let overflow_pid = (1_u64 << 32) + u64::from(std::process::id());
    let refusal = || Err("model call listener or chronology changed".to_string());
    for (field, value) in [
        ("listener_pid", serde_json::json!(0)),
        ("listener_pid", serde_json::json!(overflow_pid)),
        ("listener_pid", serde_json::Value::Null),
        ("listener_port", serde_json::json!(0)),
        ("listener_port", serde_json::json!(11434)),
        ("listener_port", serde_json::json!(49152 + 65536)),
        ("listener_port", serde_json::json!("49152")),
        ("call_started_wall_unix_ns", serde_json::json!(0)),
        ("call_started_wall_unix_ns", serde_json::json!(3)),
        (
            "call_completed_wall_unix_ns",
            serde_json::json!(observed + 1),
        ),
        ("call_completed_wall_unix_ns", serde_json::Value::Null),
        ("observed_wall_unix_ns", serde_json::json!(1)),
    ] {
        persist_changed(&fixture, |receipt| receipt[field] = value.clone());
        assert_eq!(fixture.read(), refusal(), "{field}={value}");
    }
    persist_changed(&fixture, |_| ());
    // The call started at 1 and its audit was written at `observed`.
    for (started, completed, expected) in [
        (1, u128::MAX, refusal()),
        (0, u128::from(observed) - 1, refusal()),
        (0, u128::from(observed), Ok(Some(ANSWER.to_vec()))),
    ] {
        fixture.window = super::super::super::guards::CampaignWindow {
            started_wall_unix_ns: started,
            completed_wall_unix_ns: completed,
        };
        assert_eq!(fixture.read(), expected, "window {started}..={completed}");
    }
}
