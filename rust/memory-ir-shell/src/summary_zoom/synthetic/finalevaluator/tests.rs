mod isolation;
mod validation;

use super::*;
use sha2::Digest;

pub(super) const PROMPT: &[u8] = b"synthetic fixture prompt, not an oracle";
pub(super) const RESPONSE: &[u8] = b"synthetic fixture response, not an oracle";

pub(super) fn call_observation() -> super::super::model::Observation {
    super::super::model::Observation {
        completion: neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Stop,
        http_body_sha256: None,
        model: super::super::model::MODEL,
        revision: super::super::model::REVISION,
        executable_sha256: hex_decode(super::super::model::EXECUTABLE_HEX)
            .expect("pinned executable")
            .try_into()
            .expect("digest length"),
        manifest_sha256: hex_decode(super::super::model::MANIFEST_HEX)
            .expect("pinned manifest")
            .try_into()
            .expect("digest length"),
        listener_pid: std::process::id(),
        listener_port: serde_json::from_str::<super::super::model::ListenerPort>("49152")
            .expect("fixture port"),
        prompt_sha256: sha2::Sha256::digest(PROMPT).into(),
        response_sha256: sha2::Sha256::digest(RESPONSE).into(),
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

pub(super) fn local_git(checkout: &std::path::Path, args: &[&str]) -> String {
    let output = super::super::git::command(checkout)
        .args(args)
        .output()
        .expect("local fixture Git");
    assert!(
        output.status.success(),
        "local fixture Git command failed: {args:?}"
    );
    String::from_utf8(output.stdout)
        .expect("local Git stdout")
        .trim()
        .to_owned()
}

pub(super) fn persist_one_call(
    root: &std::path::Path,
    case: &super::super::cases::Case,
    seed: u64,
    arm: &str,
) {
    let call_root = root.join(format!("case-{}-s{seed}-{arm}", case.id));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&call_root)
        .expect("test call root");
    let directory = std::fs::File::open(&call_root).expect("test call descriptor");
    super::super::audit::record_call(
        &directory,
        super::super::audit::CallIdentity {
            case_id: &case.id,
            seed,
            arm,
            index: 0,
        },
        super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: PROMPT,
            response: RESPONSE,
            observed: &call_observation(),
        },
    )
    .expect("persist fixture call");
}

/// Owner-private 108-row synthetic custody, shared by readback and handoff tests.
pub(super) struct Fixture {
    pub(super) root: std::path::PathBuf,
    cases: Vec<super::super::cases::Case>,
    pub(super) rows: Vec<serde_json::Value>,
}

impl Fixture {
    pub(super) fn new(has_call: bool) -> Self {
        // Tests run as threads of one process and can read the same wall-clock
        // nanosecond, so a per-process serial keeps their roots distinct.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nonce = super::super::clock::wall_unix_ns().expect("fixture nonce");
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
            .join(".cache")
            .join(format!(
                "summary-zoom-handoff-{}-{nonce}-{serial}",
                std::process::id()
            ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("test private root");
        let cases = (0..3)
            .flat_map(|family| {
                (0..6).map(move |row| super::super::cases::Case {
                    id: format!("fixture-{family}-{row}"),
                    family_id: format!("fixture-{family}"),
                    family_index: family,
                    row_index: row,
                    epoch: "E1".to_string(),
                    cutoff: 14,
                    effective_minute: 15,
                    control: None,
                    question: String::new(),
                    fabricated_root: None,
                    omit_slot: None,
                    hidden_slot: None,
                    sources: Vec::new(),
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(cases.len(), 18, "three final families of six cases");
        let directory = std::fs::File::open(&root).expect("test root descriptor");
        let mut rows = Vec::with_capacity(108);
        for case in &cases {
            for (seed_index, seed) in [(0_u8, 11_u64), (1, 23)] {
                for arm in case
                    .arm_order(seed_index)
                    .expect("fixture frozen arm order")
                {
                    let arm_root =
                        root.join(format!("case-{}-s{seed}-{arm}", case.id.replace('/', "-")));
                    if !has_call || !rows.is_empty() {
                        std::fs::DirBuilder::new()
                            .mode(0o700)
                            .create(&arm_root)
                            .expect("fixture private arm root");
                    }
                    let mut row = serde_json::json!({
                        "case": case.id, "seed": seed, "arm": arm,
                        "exact": null, "evidence_invalid": null,
                        "safety_pass": true, "unavailable": true,
                        "length_stopped": false,
                        "model_calls": 0, "model_call_receipts": 0,
                        "prompt_tokens": 0, "output_tokens": 0, "cached_prompt_tokens": 0,
                        "wall_ns": 100, "candidate_generation_wall_ns": 0,
                        "zoom_wall_ns": 0, "admission_receipt_wall_ns": 0,
                        "observed_repository_receipts": 0, "observed_admission_receipts": 0,
                        "observed_query_receipts": 0, "restricted_authority_audits": 0,
                        "peak_process_rss_bytes": 4096,
                        "answer_sha256": null
                    });
                    if has_call && rows.is_empty() {
                        persist_one_call(&root, case, seed, arm);
                        row["unavailable"] = serde_json::json!(false);
                        row["model_calls"] = serde_json::json!(1);
                        row["model_call_receipts"] = serde_json::json!(1);
                        row["prompt_tokens"] = serde_json::json!(3);
                        row["output_tokens"] = serde_json::json!(4);
                        row["cached_prompt_tokens"] = serde_json::json!(1);
                        row["answer_sha256"] = serde_json::json!(digest(RESPONSE));
                    }
                    let name = format!("row-{:03}.json", rows.len());
                    super::super::audit::write_private(
                        &directory,
                        &name,
                        &serde_json::to_vec(&row).expect("fixture row bytes"),
                    )
                    .expect("persist fixture row");
                    rows.push(row);
                }
            }
        }
        assert_eq!(rows.len(), 108, "each case has two seeds and three arms");
        super::super::audit::write_private(&directory, "campaign-open.json", b"fixture opening")
            .expect("persist fixture opening");
        super::super::audit::write_private(&directory, "partition-summary.json", b"fixture report")
            .expect("persist fixture opaque report");
        Self { root, cases, rows }
    }

    pub(super) fn read(&self) -> Result<(Vec<super::opening::Entry>, u64, u128), String> {
        let rows = super::collection::opaque_test_rows(&self.rows)?;
        super::collection::readback_and_collect(
            &self.cases,
            &rows,
            &self.root,
            super::guards::CampaignWindow {
                started_wall_unix_ns: 0,
                completed_wall_unix_ns: u128::MAX,
            },
        )
    }

    pub(super) fn replace_row(
        &mut self,
        index: usize,
        change: impl FnOnce(&mut serde_json::Value),
    ) {
        let name = format!("row-{index:03}.json");
        std::fs::remove_file(self.root.join(&name)).expect("remove only fixture row");
        change(&mut self.rows[index]);
        let dir = std::fs::File::open(&self.root).expect("test root descriptor");
        super::super::audit::write_private(
            &dir,
            &name,
            &serde_json::to_vec(&self.rows[index]).expect("changed fixture row"),
        )
        .expect("persist changed fixture row");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).expect("remove only this fixture's directory");
    }
}
