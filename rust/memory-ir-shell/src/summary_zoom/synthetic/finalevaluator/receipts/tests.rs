use super::*;
use sha2::Digest;
use std::os::unix::fs::DirBuilderExt;
#[path = "tests/answered.rs"]
mod answered;
#[path = "tests/caps.rs"]
mod caps;
#[path = "tests/envelope.rs"]
mod envelope;
#[path = "tests/inventory.rs"]
mod inventory;
#[path = "tests/terminal.rs"]
mod terminal;

const PROMPT: &[u8] = b"exact synthetic prompt";
const ANSWER: &[u8] = b"exact synthetic response";

struct PrivatePartition(std::path::PathBuf);

impl PrivatePartition {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nonce = super::super::super::clock::wall_unix_ns().expect("test clock");
        let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
            .join(".cache")
            .join(format!(
                "summary-zoom-receipt-{}-{nonce}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("private partition");
        Self(root)
    }
}

impl Drop for PrivatePartition {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("remove only this test's private partition");
    }
}

fn development_case() -> super::super::super::cases::Case {
    let input = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    super::super::super::cases::load(
        &input.join("COHORT.json"),
        &input.join("PREREGISTRATION_V2.md"),
        super::super::super::cases::Partition::Development,
    )
    .expect("frozen development cases")
    .into_iter()
    .next()
    .expect("first development case")
}

/// A case with the frozen roster's shape built in the test, so a test that
/// needs no cohort bytes runs in every shell check.
fn synthetic_case() -> super::super::super::cases::Case {
    super::super::super::cases::Case {
        id: "fixture-0-0".into(),
        family_id: "fixture-0".into(),
        family_index: 0,
        row_index: 0,
        epoch: "E1".into(),
        cutoff: 14,
        effective_minute: 15,
        control: None,
        question: String::new(),
        fabricated_root: None,
        omit_slot: None,
        hidden_slot: None,
        sources: (0..8)
            .map(|slot| super::super::super::cases::Source {
                id: format!("fixture-0-0-s{slot}"),
                slot,
                bytes: format!("reviewed-fixture-source-{slot}").into_bytes(),
                recorded_minute: 14,
                valid_minute: 14,
                is_target: true,
                replaces: Vec::new(),
            })
            .collect(),
    }
}

fn observed_call() -> super::super::super::model::Observation {
    super::super::super::model::Observation {
        completion: neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Stop,
        http_body_sha256: None,
        model: super::super::super::model::MODEL,
        revision: super::super::super::model::REVISION,
        executable_sha256: hex_decode(super::super::super::model::EXECUTABLE_HEX)
            .expect("pinned executable hex")
            .try_into()
            .expect("pinned executable digest"),
        manifest_sha256: hex_decode(super::super::super::model::MANIFEST_HEX)
            .expect("pinned manifest hex")
            .try_into()
            .expect("pinned manifest digest"),
        listener_pid: std::process::id(),
        listener_port: serde_json::from_value(serde_json::json!(49152)).expect("test port"),
        prompt_sha256: sha2::Sha256::digest(PROMPT).into(),
        response_sha256: sha2::Sha256::digest(ANSWER).into(),
        call_started_wall_unix_ns: 1,
        call_completed_wall_unix_ns: 2,
        prompt_tokens: 3,
        output_tokens: 4,
        requested_output_tokens: 128,
        cached_prompt_tokens: 1,
        total_duration_ns: 2,
        load_duration_ns: 0,
        prompt_duration_ns: 1,
        output_duration_ns: 1,
        attempts: 1,
    }
}

fn persisted_call(
    directory: &std::fs::File,
    case: &super::super::super::cases::Case,
) -> serde_json::Value {
    super::super::super::audit::record_call(
        directory,
        super::super::super::audit::CallIdentity {
            case_id: &case.id,
            seed: 11,
            arm: "memory_off",
            index: 0,
        },
        super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: PROMPT,
            response: ANSWER,
            observed: &observed_call(),
        },
    )
    .expect("actual private call receipt")
}

fn charged_row() -> serde_json::Value {
    serde_json::json!({
        "model_calls": 1,
        "model_call_receipts": 1,
        "wall_ns": 100,
        "peak_process_rss_bytes": 4096,
        "prompt_tokens": 3,
        "output_tokens": 4,
        "cached_prompt_tokens": 1,
        "unavailable": false,
        "length_stopped": false,
        "answer_sha256": digest(ANSWER),
    })
}

struct ReceiptFixture {
    partition: PrivatePartition,
    case: super::super::super::cases::Case,
    arm_root: std::path::PathBuf,
    directory: std::fs::File,
    receipt: serde_json::Value,
    row: serde_json::Value,
    window: super::super::guards::CampaignWindow,
}

impl ReceiptFixture {
    fn new() -> Self {
        Self::with_case(development_case())
    }

    fn synthetic() -> Self {
        Self::with_case(synthetic_case())
    }

    fn with_case(case: super::super::super::cases::Case) -> Self {
        let partition = PrivatePartition::new();
        let arm_root = partition
            .0
            .join(format!("case-{}-s11-memory_off", case.id.replace('/', "-")));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&arm_root)
            .expect("private arm");
        let directory = std::fs::File::open(&arm_root).expect("arm directory fd");
        let receipt = persisted_call(&directory, &case);
        Self {
            partition,
            case,
            arm_root,
            directory,
            receipt,
            row: charged_row(),
            window: super::super::guards::CampaignWindow {
                started_wall_unix_ns: 0,
                completed_wall_unix_ns: u128::MAX,
            },
        }
    }

    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        self.read_arm("memory_off")
    }

    fn read_arm(&self, arm: &str) -> Result<Option<Vec<u8>>, String> {
        self.read_calls(arm, 1)
    }

    fn read_calls(&self, arm: &str, count: usize) -> Result<Option<Vec<u8>>, String> {
        receipt_answer(ReceiptRead {
            root: &self.partition.0,
            case: &self.case,
            seed: 11,
            arm,
            count,
            row: &self.row,
            window: self.window,
        })
        .map(|observed| observed.answer)
    }

    fn name(&self) -> String {
        format!(
            "arm-{}-11-memory_off-0.json",
            self.case.id.replace('/', "-")
        )
    }

    fn reject_missing_and_forged(&self) {
        let name = self.name();
        let path = self.arm_root.join(&name);
        std::fs::remove_file(&path).expect("remove only test receipt");
        let partition_directory =
            std::fs::File::open(&self.partition.0).expect("partition directory fd");
        super::super::super::audit::write_private(
            &partition_directory,
            &name,
            &serde_json::to_vec(&self.receipt).expect("genuine receipt bytes"),
        )
        .expect("persist copied receipt at wrong root");
        assert!(self.read().is_err());
        let mut forged = self.receipt.clone();
        forged["seed"] = serde_json::json!(23);
        super::super::super::audit::write_private(
            &self.directory,
            &name,
            &serde_json::to_vec(&forged).expect("forged json"),
        )
        .expect("persist forged test receipt");
        assert!(self.read().is_err());
        std::fs::remove_file(&path).expect("remove forged test receipt");
    }

    fn reject_symlinked_arm_root(&self) {
        std::fs::remove_dir(&self.arm_root).expect("remove empty test arm");
        let outside = self.partition.0.join("outside");
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&outside)
            .expect("private decoy");
        let decoy = std::fs::File::open(&outside).expect("decoy fd");
        super::super::super::audit::write_private(
            &decoy,
            &self.name(),
            &serde_json::to_vec(&self.receipt).expect("genuine receipt bytes"),
        )
        .expect("write valid decoy");
        std::os::unix::fs::symlink(&outside, &self.arm_root).expect("unsafe arm symlink");
        assert!(self.read().is_err());
        std::fs::remove_file(&self.arm_root).expect("remove only test symlink");
    }
}

#[test]
fn exact_per_arm_private_call_is_read_back_but_missing_forged_or_unsafe_roots_fail() {
    let fixture = ReceiptFixture::new();
    assert_eq!(
        fixture.read().expect("exact receipt"),
        Some(ANSWER.to_vec())
    );
    fixture.reject_missing_and_forged();
    fixture.reject_symlinked_arm_root();
}
