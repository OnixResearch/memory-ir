use super::*;

const FINAL_ARM_WALL_LIMIT_NS: u128 = 12_960_000_000_000;

/// Exact ordinal-ordered private custody; never published individually.
#[derive(serde::Serialize, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) ordinal: usize,
    pub(super) case: String,
    pub(super) seed: u64,
    pub(super) arm: &'static str,
    pub(super) row_sha256: String,
    pub(super) row_bytes_len: u64,
    /// Receipt SHA-256 values in exact call-index order, never public.
    pub(super) call_receipt_sha256: Vec<String>,
    pub(super) call_receipt_bytes_len: Vec<u64>,
    /// Lexicographically ordered exact owner-private files in this arm root,
    /// including model-call receipts and denied-draft proof when present.
    pub(super) effect_names: Vec<String>,
    pub(super) effect_sha256: Vec<String>,
    pub(super) effect_bytes_len: Vec<u64>,
}

/// Only aggregate references and costs may leave owner-private FINAL custody.
#[derive(serde::Serialize)]
pub(super) struct PublicReceipt<'a> {
    pub(super) schema: &'static str,
    pub(super) selected_source_commit: &'a str,
    pub(super) selected_source_tree_oid: &'a str,
    pub(super) cohort_sha256: &'a str,
    pub(super) protocol_sha256: &'a str,
    pub(super) source_build_manifest_sha256: &'a str,
    pub(super) selection_witness_sha256: &'a str,
    pub(super) final_report_sha256: &'a str,
    pub(super) private_manifest_blake3: String,
    pub(super) final_rows: usize,
    pub(super) final_charged_tokens: u64,
    pub(super) campaign_charged_tokens: u64,
    pub(super) final_arm_wall_ns: u128,
    pub(super) campaign_arm_wall_ns: u128,
    pub(super) campaign_startup_ns: u128,
    pub(super) non_claims: [&'static str; 4],
}

pub(super) fn checked_budget(
    witnessed: &super::super::finalgate::Witness,
    report: &serde_json::Value,
    index: usize,
    charged_tokens: u64,
    final_wall_ns: u128,
) -> Result<(u64, u128), String> {
    let (campaign_charged_tokens, campaign_arm_wall_ns) =
        campaign_totals(witnessed, charged_tokens, final_wall_ns)?;
    if index != 108 || charged_tokens > 884_736 || final_wall_ns > FINAL_ARM_WALL_LIMIT_NS {
        return Err("final case coverage or budget changed".to_string());
    }
    if report["charged_tokens"].as_u64() != Some(charged_tokens) {
        return Err("final case coverage or budget changed".to_string());
    }
    if campaign_charged_tokens > 2_654_208 {
        return Err("final case coverage or budget changed".to_string());
    }
    if campaign_arm_wall_ns > 38_880_u128.saturating_mul(1_000_000_000) {
        return Err("final case coverage or budget changed".to_string());
    }
    Ok((campaign_charged_tokens, campaign_arm_wall_ns))
}

pub(super) fn checked_final_startup(
    report: &super::collection::OpaqueReport,
    witnessed: &super::super::finalgate::Witness,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<(u128, u128), String> {
    let now = clock()?;
    let previous_startup_ns = witnessed
        .development_startup_ns
        .checked_add(witnessed.selection_startup_ns)
        .ok_or("witness startup accounting overflow")?;
    let started_wall_unix_ns: u64 = report
        .started_wall_unix_ns
        .try_into()
        .map_err(|_| "final start observation missing")?;
    let completed_wall_unix_ns: u64 = report
        .completed_wall_unix_ns
        .try_into()
        .map_err(|_| "final completion observation missing")?;
    let startup_ns: u64 = report
        .startup_ns
        .try_into()
        .map_err(|_| "final startup observation missing")?;
    let total = campaign_startup_observed(
        StartupObservation {
            model_store: &report.model_store,
            interval: Interval {
                startup_ns: u128::from(startup_ns),
                started: u128::from(started_wall_unix_ns),
                completed: u128::from(completed_wall_unix_ns),
            },
        },
        &witnessed.model_store,
        CampaignTime {
            previous_startup_ns,
            selection_completed_wall_unix_ns: witnessed.selection_completed_wall_unix_ns,
            now_wall_unix_ns: now,
        },
    )?;
    Ok((total, now))
}

pub(super) fn checked_final_budget(
    report: &super::collection::OpaqueReport,
    witnessed: &super::super::finalgate::Witness,
    row_count: usize,
    charged_tokens: u64,
    final_wall_ns: u128,
) -> Result<(u64, u128), String> {
    let metadata = serde_json::json!({"charged_tokens": report.charged_tokens});
    checked_budget(
        witnessed,
        &metadata,
        row_count,
        charged_tokens,
        final_wall_ns,
    )
}

pub(super) fn checked_opaque_report(
    final_root: &std::path::Path,
    seals: SourceSeals<'_>,
) -> Result<(Vec<u8>, super::collection::OpaqueReport), String> {
    let bytes = super::super::finalgate::read_private(final_root, "partition-summary.json")?;
    let report: super::collection::OpaqueReport = serde_json::from_slice(&bytes)
        .map_err(|_| "FINAL report metadata or unopened-label embargo malformed")?;
    let is_complete_unopened_final = report.partition == "final"
        && report.observed_rows == 108
        && report.rows.len() == 108
        && !report.is_evidence_invalid;
    if !is_complete_unopened_final {
        return Err("FINAL report incomplete or invalid".to_string());
    }
    source_matches(
        seals,
        &serde_json::json!({"source_commit": &report.source_commit}),
    )?;
    Ok((bytes, report))
}

fn campaign_totals(
    witnessed: &super::super::finalgate::Witness,
    charged_tokens: u64,
    final_wall_ns: u128,
) -> Result<(u64, u128), String> {
    let campaign_charged_tokens = witnessed
        .development_tokens
        .checked_add(witnessed.selection_tokens)
        .and_then(|total| total.checked_add(charged_tokens))
        .ok_or("three-partition token total overflow")?;
    let campaign_arm_wall_ns = witnessed
        .development_wall_ns
        .checked_add(witnessed.selection_wall_ns)
        .and_then(|total| total.checked_add(final_wall_ns))
        .ok_or("three-partition wall total overflow")?;
    Ok((campaign_charged_tokens, campaign_arm_wall_ns))
}

pub(super) struct Readback {
    pub(super) report_bytes: Vec<u8>,
    pub(super) witness_bytes: Vec<u8>,
    pub(super) entries: Vec<Entry>,
    pub(super) ledger: super::collection::LedgerSeal,
    pub(super) started_readback: u128,
    pub(super) campaign_startup_ns: u128,
    pub(super) charged_tokens: u64,
    pub(super) final_wall_ns: u128,
    pub(super) campaign_charged_tokens: u64,
    pub(super) campaign_arm_wall_ns: u128,
}

pub(super) fn collect_readback(
    paths: &super::handoff::FinalPaths<'_>,
    source: &super::handoff::BoundSource,
    cases: &[super::super::cases::Case],
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<Readback, String> {
    let (report_bytes, report) = checked_opaque_report(
        paths.final_root,
        SourceSeals {
            current: &source.source_commit,
            witnessed: &source.witnessed.source_commit,
        },
    )?;
    let (campaign_startup_ns, started_readback) =
        checked_final_startup(&report, &source.witnessed, clock)?;
    let witness_bytes = super::super::finalgate::read_private(
        paths.witness.parent().ok_or("witness root missing")?,
        "selection-witness.json",
    )?;
    let rows = &report.rows;
    let window = super::guards::CampaignWindow {
        started_wall_unix_ns: report.started_wall_unix_ns,
        completed_wall_unix_ns: report.completed_wall_unix_ns,
    };
    let (entries, charged_tokens, final_wall_ns) =
        super::collection::readback_and_collect(cases, rows, paths.final_root, window)?;
    let ledger = super::collection::verified_external_ledger(
        &source.supervisor_root,
        super::collection::LedgerSource {
            commit: &source.source_commit,
            tree_oid: &source.selected_source_tree_oid,
        },
        report.completed_wall_unix_ns,
        rows,
    )?;
    let (campaign_charged_tokens, campaign_arm_wall_ns) = checked_final_budget(
        &report,
        &source.witnessed,
        entries.len(),
        charged_tokens,
        final_wall_ns,
    )?;
    Ok(Readback {
        report_bytes,
        witness_bytes,
        entries,
        ledger,
        started_readback,
        campaign_startup_ns,
        charged_tokens,
        final_wall_ns,
        campaign_charged_tokens,
        campaign_arm_wall_ns,
    })
}

/// Stable binary Merkle tree of the exact ordinal-ordered private handoff entries.
pub(super) fn ordered_tree(entries: &[Entry]) -> Result<String, String> {
    if entries.len() != 108
        || entries
            .iter()
            .enumerate()
            .any(|(index, entry)| entry.ordinal != index)
    {
        return Err("FINAL ordered-entry coverage changed".to_string());
    }
    let mut level = Vec::with_capacity(entries.len());
    for entry in entries {
        let bytes = serde_json::to_vec(entry).map_err(|_| "FINAL entry encoding failed")?;
        let mut leaf = blake3::Hasher::new();
        leaf.update(b"neural-stream.summary-zoom-final-handoff.leaf.v1\0");
        leaf.update(&(bytes.len() as u64).to_le_bytes());
        leaf.update(&bytes);
        level.push(leaf.finalize());
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let mut node = blake3::Hasher::new();
            node.update(b"neural-stream.summary-zoom-final-handoff.node.v1\0");
            node.update(&[pair.len() as u8]);
            for hash in pair {
                node.update(hash.as_bytes());
            }
            next.push(node.finalize());
        }
        level = next;
    }
    Ok(level[0].to_hex().to_string())
}

pub(super) struct SelectedRevision<'a> {
    pub(super) commit: &'a str,
    pub(super) tree_oid: &'a str,
}

pub(super) fn unchanged_source(
    checkout: &std::path::Path,
    evidence_checkout: &std::path::Path,
    revision: SelectedRevision<'_>,
) -> Result<(), String> {
    let is_selected_revision = super::super::run::committed_source_revision()? == revision.commit
        && git_revision(checkout, "HEAD^{tree}")? == revision.tree_oid
        && git_revision(evidence_checkout, "HEAD")? == revision.commit;
    if !is_selected_revision {
        return Err("source or evidence checkout moved during FINAL handoff".to_string());
    }
    ensure_clean_checkout(checkout)?;
    ensure_clean_checkout(evidence_checkout)
}

pub(super) fn deny_opened_labels(root: &std::path::Path) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join("final-evaluation.json")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(_) | Err(_) => Err("FINAL labels were already opened or cannot be excluded".to_string()),
    }
}
