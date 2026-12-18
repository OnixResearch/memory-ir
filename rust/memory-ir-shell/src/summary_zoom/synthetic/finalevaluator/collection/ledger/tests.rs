use super::*;

mod clock;

const COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TREE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const UNIT: &str = "ns-summary-zoom-fixture.scope";
const CGROUP: &str = "/user.slice/ns-summary-zoom-fixture.scope";

struct ExternalFixture {
    owner: super::super::super::tests::Fixture,
    ledger: Vec<u8>,
}

impl ExternalFixture {
    fn new() -> Self {
        let owner = super::super::super::tests::Fixture::new(false);
        let clock = serde_json::json!({
            "schema": "neural-stream.summary-zoom-campaign-clock.v1",
            "campaign_id": "summary-zoom-prospective-20261007-d",
            "canonical_parent": owner.root.to_str().expect("fixture path"),
            "source_commit": COMMIT, "source_tree_oid": TREE,
            "source_certificate_tag_oid": "c".repeat(40),
            "source_certificate_binary_sha256": "d".repeat(64),
            "source_build_manifest_sha256": "e".repeat(64),
            "source_certificate_cli":
                std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE).join("target/cargo/debug/summary-zoom-source-certificate")
                    .to_str().expect("fixture source certificate CLI"),
            "python_executable": "/pinned/python", "boot_id": "fixture-boot",
            "start_boottime_ns": 1, "start_wall_unix_ns": 1,
            "watchdog_unit": "fixture-watchdog.service"
        });
        let directory = std::fs::File::open(&owner.root).expect("private fixture descriptor");
        super::super::super::super::audit::write_private(
            &directory,
            "campaign-clock.json",
            &serde_json::to_vec(&clock).expect("synthetic clock"),
        )
        .expect("persist synthetic clock");
        let mut ledger = Vec::with_capacity(131_072);
        let campaign_deadline = 1_u128
            .checked_add(CAMPAIGN_NS)
            .expect("synthetic campaign deadline");
        for ordinal in 0..108_usize {
            let started = 1_000_u128
                .checked_add(
                    (ordinal as u128)
                        .checked_mul(1_000)
                        .expect("synthetic ordinal offset"),
                )
                .expect("synthetic start BOOTTIME");
            let start_received = started.checked_add(10).expect("START receive BOOTTIME");
            let done_produced = started.checked_add(100).expect("DONE produce BOOTTIME");
            let done_received = started.checked_add(110).expect("DONE receive BOOTTIME");
            let expiry = started.checked_add(ARM_NS).expect("synthetic arm expiry");
            for (kind, producer, receiver) in [
                ("START", started, start_received),
                ("DONE", done_produced, done_received),
            ] {
                let event = serde_json::json!({
                    "schema": "neural-stream.summary-zoom-arm-event.v1",
                    "partition": "final", "ordinal": ordinal, "kind": kind,
                    "producer_boottime_ns": producer, "receiver_boottime_ns": receiver,
                    "expiry_boottime_ns": expiry,
                    "partition_deadline_boottime_ns": 900_u128 + 13_200_000_000_000_u128,
                    "campaign_deadline_boottime_ns": campaign_deadline,
                    "boot_id": "fixture-boot", "source_commit": COMMIT,
                    "source_tree_oid": TREE, "unit": UNIT,
                    "invocation_id": "1".repeat(32), "cgroup_path": CGROUP,
                    "permit_sha256": "c".repeat(64)
                });
                let serialized_event = serde_json::to_vec(&event).expect("synthetic event");
                let next_length_bytes = ledger
                    .len()
                    .checked_add(serialized_event.len())
                    .and_then(|length| length.checked_add(1))
                    .expect("synthetic ledger length");
                assert!(
                    next_length_bytes <= 1_048_576,
                    "synthetic ledger must fit the production byte bound"
                );
                ledger.extend(serialized_event);
                ledger.push(b'\n');
            }
        }
        super::super::super::super::audit::write_private(&directory, LEDGER, &ledger)
            .expect("persist 216 events");
        let success = serde_json::json!({
            "schema": "neural-stream.summary-zoom-partition-supervised.v1",
            "partition": "final", "observed_rows": 108, "boot_id": "fixture-boot",
            "scope_unit": UNIT, "scope_invocation_id": "1".repeat(32),
            "scope_cgroup": CGROUP, "scope_started_boottime_ns": 900,
            "scope_runtime_seconds": 13_200, "scope_permit_sha256": "c".repeat(64),
            "partition_startup_boottime_ns": 10, "campaign_startup_boottime_ns": 20,
            "completed_boottime_ns": 120_000, "completed_wall_unix_ns": 1_000,
            "arm_ledger_name": LEDGER, "arm_ledger_sha256": super::super::super::digest(&ledger),
            "arm_ledger_bytes_len": ledger.len(),
            "arm_ledger_blake3": blake3::hash(&ledger).to_hex().as_str(),
            "arm_ledger_events": 216
        });
        super::super::super::super::audit::write_private(
            &directory,
            "campaign-final-complete.json",
            &serde_json::to_vec(&success).expect("synthetic success"),
        )
        .expect("persist synthetic success");
        Self { owner, ledger }
    }

    fn verify(&self) -> Result<super::super::LedgerSeal, String> {
        let rows = super::super::opaque_test_rows(&self.owner.rows)?;
        super::super::verified_external_ledger(
            &self.owner.root,
            super::super::LedgerSource {
                commit: COMMIT,
                tree_oid: TREE,
            },
            900,
            &rows,
        )
    }

    fn replace_ledger(&mut self, changed: Vec<u8>, rebind_success: bool) {
        let root = &self.owner.root;
        let directory = std::fs::File::open(root).expect("private descriptor");
        std::fs::remove_file(root.join(LEDGER)).expect("remove only fixture ledger");
        super::super::super::super::audit::write_private(&directory, LEDGER, &changed)
            .expect("persist changed fixture ledger");
        if rebind_success {
            let path = root.join("campaign-final-complete.json");
            let bytes = super::super::super::super::finalgate::read_private(
                root,
                "campaign-final-complete.json",
            )
            .expect("fixture success bytes");
            let mut success: serde_json::Value =
                serde_json::from_slice(&bytes).expect("fixture success metadata");
            success["arm_ledger_sha256"] = serde_json::json!(super::super::super::digest(&changed));
            success["arm_ledger_blake3"] =
                serde_json::json!(blake3::hash(&changed).to_hex().to_string());
            success["arm_ledger_bytes_len"] = serde_json::json!(changed.len());
            std::fs::remove_file(path).expect("remove only fixture success");
            super::super::super::super::audit::write_private(
                &directory,
                "campaign-final-complete.json",
                &serde_json::to_vec(&success).expect("changed success metadata"),
            )
            .expect("persist changed success");
        }
        self.ledger = changed;
    }

    fn replace_clock(&self, clock: &serde_json::Value) {
        std::fs::remove_file(self.owner.root.join("campaign-clock.json"))
            .expect("remove only fixture clock");
        let directory = std::fs::File::open(&self.owner.root).expect("private fixture descriptor");
        super::super::super::super::audit::write_private(
            &directory,
            "campaign-clock.json",
            &serde_json::to_vec(clock).expect("changed clock metadata"),
        )
        .expect("persist changed clock");
    }
}

fn line_end(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .position(|byte| *byte == b'\n')
        .expect("synthetic event line")
        .checked_add(1)
        .expect("synthetic event line boundary")
}

#[test]
fn complete_external_216_events_bind_exact_rows_and_scope() {
    let fixture = ExternalFixture::new();
    let sealed = fixture
        .verify()
        .expect("independent 108-pair BOOTTIME verification");
    assert_eq!(sealed.arm_ledger_name, LEDGER);
    assert_eq!(sealed.arm_ledger_events, 216);
    assert_eq!(
        sealed.arm_ledger_sha256,
        super::super::super::digest(&fixture.ledger)
    );
    assert_eq!(
        sealed.arm_ledger_blake3,
        blake3::hash(&fixture.ledger).to_hex().as_str()
    );
    assert_eq!(sealed.arm_ledger_bytes_len, fixture.ledger.len() as u64);
}

#[test]
fn missing_or_altered_external_ledger_denies_custody() {
    let mut altered = ExternalFixture::new();
    altered.ledger[0] = b'!';
    altered.replace_ledger(altered.ledger.clone(), false);
    assert!(
        altered.verify().is_err(),
        "success digest cannot bless altered bytes"
    );
    let missing = ExternalFixture::new();
    std::fs::remove_file(missing.owner.root.join(LEDGER)).expect("remove only fixture ledger");
    assert!(
        missing.verify().is_err(),
        "missing external ledger denies handoff"
    );
}

#[test]
fn rehashed_swapped_start_done_or_ordinal_still_denies_custody() {
    let mut swapped = ExternalFixture::new();
    let first_end = line_end(&swapped.ledger);
    let second_end = first_end
        .checked_add(line_end(&swapped.ledger[first_end..]))
        .expect("second synthetic event line boundary");
    let mut forged = Vec::with_capacity(swapped.ledger.len());
    forged.extend_from_slice(&swapped.ledger[first_end..second_end]);
    forged.extend_from_slice(&swapped.ledger[..first_end]);
    forged.extend_from_slice(&swapped.ledger[second_end..]);
    swapped.replace_ledger(forged, true);
    assert!(
        swapped.verify().is_err(),
        "matching forged digest cannot swap START and DONE"
    );
}

#[test]
fn rehashed_deadline_or_row_wall_overrun_denies_custody() {
    let mut changed = ExternalFixture::new();
    let first_end = line_end(&changed.ledger);
    let mut first: serde_json::Value =
        serde_json::from_slice(&changed.ledger[..first_end]).expect("synthetic event metadata");
    first["expiry_boottime_ns"] = serde_json::json!(
        1_000_u128
            .checked_add(ARM_NS)
            .and_then(|expiry| expiry.checked_add(1))
            .expect("forged synthetic arm expiry")
    );
    let mut forged = serde_json::to_vec(&first).expect("changed event");
    forged.push(b'\n');
    forged.extend_from_slice(&changed.ledger[first_end..]);
    changed.replace_ledger(forged, true);
    assert!(
        changed.verify().is_err(),
        "rewritten success digest cannot extend deadlines"
    );
    let fixture = ExternalFixture::new();
    let mut rows =
        super::super::opaque_test_rows(&fixture.owner.rows).expect("synthetic opaque rows");
    rows[0].wall_ns = 101;
    assert!(
        super::super::verified_external_ledger(
            &fixture.owner.root,
            super::super::LedgerSource {
                commit: COMMIT,
                tree_oid: TREE,
            },
            900,
            &rows,
        )
        .is_err()
    );
}
