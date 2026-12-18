//! Synthetic claim fixtures never open the canonical campaign parent.
use super::*;
use std::os::unix::fs::PermissionsExt;

fn fixture_clock(parent: &std::path::Path, checkout: &std::path::Path) -> serde_json::Value {
    let head_bytes = git_output(checkout, &["rev-parse", "--verify", "HEAD"]).expect("HEAD");
    let head = std::str::from_utf8(&head_bytes).expect("hex").trim();
    let start_boottime_ns =
        crate::summary_zoom::synthetic::clock::boottime_now_ns().expect("boottime");
    let start_wall_unix_ns = crate::summary_zoom::synthetic::clock::wall_unix_ns().expect("wall");
    serde_json::json!({
        "schema": "neural-stream.summary-zoom-campaign-clock.v1",
        "campaign_id": CAMPAIGN_ID,
        "canonical_parent": parent.to_str().expect("path"),
        "source_commit": head,
        "source_tree_oid": super::freeze::tree_oid(checkout, head).expect("tree"),
        "python_executable": crate::summary_zoom::synthetic::model::PYTHON_PATH,
        "boot_id": std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .expect("boot").trim(),
        "start_boottime_ns": start_boottime_ns,
        "start_wall_unix_ns": start_wall_unix_ns,
        "watchdog_unit": "ns-summary-zoom-watch-aaaaaaaaaaaaaaaaaaaaaaaa.service",
        "source_certificate_tag_oid": "a".repeat(40),
        "source_certificate_binary_sha256": "b".repeat(64),
        "source_build_manifest_sha256": "c".repeat(64),
        "source_certificate_cli": std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE).join("target/cargo/debug/summary-zoom-source-certificate"),
    })
}

fn write_clock(path: &std::path::Path, value: &serde_json::Value) {
    std::fs::write(
        path,
        serde_json::to_vec(value).expect("clock serialization"),
    )
    .expect("write fixture clock");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).expect("private claim");
}

#[test]
fn sole_clock_claim_gates_certificate_issue_and_reboot_or_second_claim_denies() {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("checkout");
    let scratch = std::env::temp_dir().join(format!(
        "summary-zoom-clock-{}-{}",
        std::process::id(),
        crate::summary_zoom::synthetic::clock::wall_unix_ns().expect("now")
    ));
    std::fs::create_dir(&scratch).expect("scratch");
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700))
        .expect("private scratch");
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    let mut clock = fixture_clock(&scratch, checkout);
    let claim = scratch.join("campaign-clock.json");
    write_clock(&claim, &clock);
    assert!(custody::claimed_clock(&scratch, checkout, true).is_ok());
    let original_tree = clock["source_tree_oid"].clone();
    clock["source_tree_oid"] = serde_json::json!("0".repeat(40));
    write_clock(&claim, &clock);
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    clock["source_tree_oid"] = original_tree;
    write_clock(&claim, &clock);
    let original_python = clock["python_executable"].clone();
    clock["python_executable"] = serde_json::json!("/usr/bin/python3.14");
    write_clock(&claim, &clock);
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    clock["python_executable"] = original_python;
    let original_manifest = clock["source_build_manifest_sha256"].clone();
    clock["source_build_manifest_sha256"] = serde_json::json!("C".repeat(64));
    write_clock(&claim, &clock);
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    clock["source_build_manifest_sha256"] = original_manifest;
    write_clock(&claim, &clock);
    let second = scratch.join(CERTIFICATE_NAME);
    std::fs::write(&second, b"already-issued").expect("second file");
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    std::fs::remove_file(second).expect("remove fixture second file");
    clock["boot_id"] = serde_json::json!("00000000-0000-0000-0000-000000000000");
    write_clock(&claim, &clock);
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    std::fs::write(&claim, b"corrupt").expect("corrupt fixture");
    assert!(custody::claimed_clock(&scratch, checkout, true).is_err());
    std::fs::remove_file(claim).expect("remove claim");
    std::fs::remove_dir(scratch).expect("remove fixture");
}
