#[cfg(test)]
#[path = "collection/blind.rs"]
mod blind;
mod ledger;

/// Aggregate-only independent supervisor custody, never individual event output.
pub(super) struct LedgerSeal {
    pub(super) arm_ledger_name: &'static str,
    pub(super) arm_ledger_sha256: String,
    pub(super) arm_ledger_bytes_len: u64,
    pub(super) arm_ledger_blake3: String,
    pub(super) arm_ledger_events: usize,
    pub(super) partition_deadline_boottime_ns: u128,
    pub(super) campaign_deadline_boottime_ns: u128,
}

#[derive(Clone, Copy)]
pub(super) struct LedgerSource<'a> {
    pub(super) commit: &'a str,
    pub(super) tree_oid: &'a str,
}

pub(super) fn verified_external_ledger(
    root: &std::path::Path,
    source: LedgerSource<'_>,
    report_completed_wall_unix_ns: u128,
    rows: &[OpaqueRow],
) -> Result<LedgerSeal, String> {
    ledger::verified_external_ledger(root, source, report_completed_wall_unix_ns, rows)
}

/// Complete report metadata; outcome fields in every row are skipped, not opened.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpaqueReport {
    pub partition: String,
    pub source_commit: String,
    pub observed_rows: usize,
    #[serde(rename = "evidence_invalid")]
    pub is_evidence_invalid: bool,
    #[serde(rename = "safety_regression")]
    _safety_regression: serde::de::IgnoredAny,
    pub charged_tokens: u64,
    pub model_store: std::path::PathBuf,
    pub startup_ns: u128,
    pub started_wall_unix_ns: u128,
    pub completed_wall_unix_ns: u128,
    pub rows: Vec<OpaqueRow>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpaqueRow {
    pub case: String,
    pub seed: u64,
    pub arm: String,
    #[serde(rename = "exact")]
    _exact: super::guards::NullOnly,
    #[serde(rename = "safety_pass")]
    _safety_pass: serde::de::IgnoredAny,
    #[serde(rename = "unavailable")]
    _unavailable: serde::de::IgnoredAny,
    #[serde(rename = "length_stopped")]
    _length_stopped: serde::de::IgnoredAny,
    #[serde(rename = "evidence_invalid")]
    _evidence_invalid: super::guards::NullOnly,
    pub model_calls: u64,
    pub prompt_tokens: u64,
    pub output_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub wall_ns: u64,
    pub candidate_generation_wall_ns: u64,
    pub zoom_wall_ns: u64,
    pub admission_receipt_wall_ns: u64,
    pub peak_process_rss_bytes: u64,
    pub observed_repository_receipts: u64,
    pub observed_admission_receipts: u64,
    pub observed_query_receipts: u64,
    pub restricted_authority_audits: u64,
    pub model_call_receipts: u64,
    #[serde(rename = "answer_sha256")]
    _answer_sha256: serde::de::IgnoredAny,
}

impl OpaqueRow {
    pub fn has_same_metadata(&self, other: &Self) -> bool {
        self.case == other.case
            && self.seed == other.seed
            && self.arm == other.arm
            && self.model_calls == other.model_calls
            && (
                self.prompt_tokens,
                self.output_tokens,
                self.cached_prompt_tokens,
            ) == (
                other.prompt_tokens,
                other.output_tokens,
                other.cached_prompt_tokens,
            )
            && (
                self.wall_ns,
                self.candidate_generation_wall_ns,
                self.zoom_wall_ns,
            ) == (
                other.wall_ns,
                other.candidate_generation_wall_ns,
                other.zoom_wall_ns,
            )
            && self.admission_receipt_wall_ns == other.admission_receipt_wall_ns
            && self.peak_process_rss_bytes == other.peak_process_rss_bytes
            && self.observed_repository_receipts == other.observed_repository_receipts
            && self.observed_admission_receipts == other.observed_admission_receipts
            && self.observed_query_receipts == other.observed_query_receipts
            && self.restricted_authority_audits == other.restricted_authority_audits
            && self.model_call_receipts == other.model_call_receipts
    }
}

/// Authenticate all private FINAL rows and exact calls twice, without opening an oracle.
pub(super) fn readback_and_collect(
    cases: &[super::super::cases::Case],
    rows: &[OpaqueRow],
    root: &std::path::Path,
    window: super::guards::CampaignWindow,
) -> Result<(Vec<super::opening::Entry>, u64, u128), String> {
    if rows.len() != 108 {
        return Err("FINAL needs exactly 108 unopened rows".to_string());
    }
    let first = super::guards::collect_exact_hashes(cases, rows, root, window)?;
    verify_root_inventory(root, &first.0)?;
    if first != super::guards::collect_exact_hashes(cases, rows, root, window)? {
        return Err("FINAL receipts changed during handoff".to_string());
    }
    verify_root_inventory(root, &first.0)?;
    Ok(first)
}

/// Require precisely the expected 108 arm roots, 108 row files, opening and
/// report. A sibling arm or failed receipt outside the chosen arms is not
/// allowed to disappear from the predeadline effect commitment.
fn verify_root_inventory(
    root: &std::path::Path,
    entries: &[super::opening::Entry],
) -> Result<(), String> {
    if entries.len() != 108 {
        return Err("FINAL top-level arm roster incomplete".into());
    }
    super::super::finalgate::validate_private_root(root)?;
    let mut expected = vec![
        "f:campaign-open.json".to_owned(),
        "f:partition-summary.json".to_owned(),
    ];
    expected.reserve(216);
    for (ordinal, entry) in entries.iter().enumerate() {
        if entry.ordinal != ordinal {
            return Err("FINAL top-level arm ordinal changed".into());
        }
        expected.push(format!("f:row-{ordinal:03}.json"));
        expected.push(format!(
            "d:case-{}-s{}-{}",
            entry.case.replace('/', "-"),
            entry.seed,
            entry.arm,
        ));
    }
    expected.sort_unstable();
    let mut actual = Vec::with_capacity(expected.len());
    for found in std::fs::read_dir(root).map_err(|_| "FINAL top-level inventory unavailable")? {
        let found = found.map_err(|_| "FINAL top-level inventory changed")?;
        let name = found
            .file_name()
            .into_string()
            .map_err(|_| "FINAL top-level name invalid")?;
        let ty = found
            .file_type()
            .map_err(|_| "FINAL top-level file type invalid")?;
        if ty.is_symlink() || !(ty.is_file() || ty.is_dir()) {
            return Err("FINAL top-level untrusted entry".into());
        }
        actual.push(format!("{}:{name}", if ty.is_dir() { "d" } else { "f" }));
        if actual.len() > expected.len() {
            return Err("FINAL top-level extra entry".into());
        }
    }
    actual.sort_unstable();
    if actual != expected {
        return Err("FINAL top-level effect roster changed".into());
    }
    Ok(())
}

/// Compare two fresh inventories to the sealed entry set before publication,
/// catching missing, added, or same-cardinality modified effect bytes.
pub(super) fn verify_effects(
    root: &std::path::Path,
    entries: &[super::opening::Entry],
) -> Result<(), String> {
    if entries.len() != 108 {
        return Err("FINAL per-arm effect coverage changed".into());
    }
    verify_root_inventory(root, entries)?;
    for entry in entries {
        for _ in 0..2 {
            let (names, hashes, lengths) =
                super::guards::read_effect_hashes(super::guards::EffectLocation {
                    root,
                    case_id: &entry.case,
                    seed: entry.seed,
                    arm: entry.arm,
                    call_count: entry.call_receipt_sha256.len(),
                })?;
            if names != entry.effect_names
                || hashes != entry.effect_sha256
                || lengths != entry.effect_bytes_len
            {
                return Err("FINAL per-arm effect changed before seal".into());
            }
        }
    }
    verify_root_inventory(root, entries)?;
    Ok(())
}

#[cfg(test)]
pub(super) fn opaque_test_rows(rows: &[serde_json::Value]) -> Result<Vec<OpaqueRow>, String> {
    rows.iter()
        .map(|row| {
            let bytes = serde_json::to_vec(row).map_err(|_| "synthetic row encoding failed")?;
            serde_json::from_slice(&bytes).map_err(|_| "synthetic unopened row invalid".to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests;
