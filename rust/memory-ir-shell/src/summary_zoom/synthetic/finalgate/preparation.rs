use super::*;

#[derive(serde::Deserialize)]
struct SupervisedPartition {
    schema: String,
    partition: String,
    observed_rows: usize,
    arm_ledger_name: String,
    arm_ledger_sha256: String,
    arm_ledger_bytes_len: u64,
    arm_ledger_blake3: String,
    arm_ledger_events: usize,
}

pub(super) fn bind_supervised_partition(
    parent: &std::path::Path,
    partition: &str,
) -> Result<(String, String), String> {
    let success_bytes = read_private(parent, &format!("campaign-{partition}-complete.json"))?;
    let success: SupervisedPartition = serde_json::from_slice(&success_bytes)
        .map_err(|_| "prefinal supervisor success malformed")?;
    let ledger_name = format!("campaign-{partition}-arm-events.jsonl");
    let has_partition_coverage = success.schema
        == "neural-stream.summary-zoom-partition-supervised.v1"
        && success.partition == partition
        && success.observed_rows == 108;
    let has_arm_ledger = success.arm_ledger_name == ledger_name && success.arm_ledger_events == 216;
    if !(has_partition_coverage && has_arm_ledger) {
        return Err("prefinal external arm ledger incomplete".to_string());
    }
    let ledger_bytes = read_private(parent, &ledger_name)?;
    if success.arm_ledger_bytes_len != ledger_bytes.len() as u64
        || success.arm_ledger_sha256 != sha256(&ledger_bytes)
        || success.arm_ledger_blake3 != blake3::hash(&ledger_bytes).to_hex().as_str()
    {
        return Err("prefinal external arm ledger differs from supervisor success".to_string());
    }
    Ok((sha256(&success_bytes), success.arm_ledger_sha256))
}

/// Metadata-only campaign opening, written before any row or report exists.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CampaignOpening {
    schema: String,
    pub(super) partition: String,
    pub(super) source_commit: String,
    pub(super) observed_wall_unix_ns: u128,
    evidence_invalid_until_complete_report: bool,
    verdict_until_complete_report: String,
}

pub(super) fn checked_open_campaign(
    root: &std::path::Path,
    expected: &str,
) -> Result<CampaignOpening, String> {
    // Witness must reject a FINAL root without even reading its report bytes.
    let bytes = read_private(root, "campaign-open.json")?;
    let opening: CampaignOpening =
        serde_json::from_slice(&bytes).map_err(|_| "private campaign opening malformed")?;
    if opening.partition != expected {
        return Err("partition name differs from preregistration".to_string());
    }
    let has_valid_opening = opening.schema == "neural-stream.summary-zoom-campaign-open.v1"
        && opening.observed_wall_unix_ns > 0
        && opening.evidence_invalid_until_complete_report
        && opening.verdict_until_complete_report == "SUMMARY_ZOOM_EVIDENCE_INVALID";
    if !has_valid_opening {
        return Err("private campaign opening invalid".to_string());
    }
    Ok(opening)
}

pub(crate) fn chronological(
    development: &PartitionReport,
    selection: &PartitionReport,
    observed_wall_unix_ns: u128,
) -> Result<(), String> {
    if development.model_store != selection.model_store {
        return Err("development and selection model imports differ".to_string());
    }
    if development.completed_wall_unix_ns >= selection.started_wall_unix_ns {
        return Err("selection did not follow development".to_string());
    }
    if selection.completed_wall_unix_ns >= observed_wall_unix_ns {
        return Err(
            "development, selection, or model import not chronologically bound".to_string(),
        );
    }
    Ok(())
}

/// A distinct offline observer checks both complete partitions and writes an
/// exclusive private witness, without reading final cases or opening labels.
/// The injected physical clock is sampled again after both full readbacks.
pub fn prepare_final_witness(
    development_root: &std::path::Path,
    selection_root: &std::path::Path,
    witness_root: &std::path::Path,
    reviewer: Reviewer<'_>,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<std::path::PathBuf, String> {
    let parent = canonical_campaign_parent()?;
    fixed_witness_paths(&parent, development_root, selection_root, witness_root)?;
    checked_reviewer(reviewer)?;
    let (development_supervisor_success_sha256, development_arm_ledger_sha256) =
        bind_supervised_partition(&parent, "development")?;
    let (selection_supervisor_success_sha256, selection_arm_ledger_sha256) =
        bind_supervised_partition(&parent, "selection")?;
    let (development, development_sha256, development_wall_ns) = report(
        development_root,
        super::super::cases::Partition::Development,
        clock,
    )?;
    let (selection, selection_sha256, selection_wall_ns) = report(
        selection_root,
        super::super::cases::Partition::Selection,
        clock,
    )?;
    let commit = super::super::run::committed_source_revision()?;
    let development_root =
        std::fs::canonicalize(development_root).map_err(|_| "development root moved")?;
    let selection_root =
        std::fs::canonicalize(selection_root).map_err(|_| "selection root moved")?;
    if selection.source_commit != commit {
        return Err("selection source differs from committed implementation".to_string());
    }
    if development_root == selection_root {
        return Err("selection root is not distinct from development".to_string());
    }
    if development.source_commit.len() != 40 {
        return Err("selection is not a distinct complete committed implementation".to_string());
    }
    assert!(development.startup_ns > 0);
    assert!(selection.startup_ns > 0);
    let observed_wall_unix_ns = clock()?;
    chronological(&development, &selection, observed_wall_unix_ns)?;
    let startup_ns = development
        .startup_ns
        .checked_add(selection.startup_ns)
        .ok_or("witness startup total overflow")?;
    if startup_ns >= CAMPAIGN_STARTUP_NS {
        return Err("development and selection exhausted campaign startup allowance".to_string());
    }
    let witness = Witness {
        schema: SCHEMA.to_owned(),
        reviewer_role: reviewer.role.to_owned(),
        reviewer_identity: reviewer.identity.to_owned(),
        development_arm_ledger_sha256,
        selection_arm_ledger_sha256,
        development_supervisor_success_sha256,
        selection_supervisor_success_sha256,
        development_root,
        development_sha256,
        selection_root,
        selection_sha256,
        source_commit: commit,
        development_tokens: development.charged_tokens,
        selection_tokens: selection.charged_tokens,
        model_store: development.model_store,
        development_startup_ns: development.startup_ns,
        selection_startup_ns: selection.startup_ns,
        development_completed_wall_unix_ns: development.completed_wall_unix_ns,
        selection_completed_wall_unix_ns: selection.completed_wall_unix_ns,
        development_wall_ns,
        selection_wall_ns,
        observed_wall_unix_ns,
        observer_pid: std::process::id(),
    };
    publish_final_witness(witness_root, &witness)
}

fn publish_final_witness(
    witness_root: &std::path::Path,
    witness: &Witness,
) -> Result<std::path::PathBuf, String> {
    let directory = super::super::run::private_campaign_root(witness_root)?;
    let bytes = serde_json::to_vec(witness).map_err(|_| "witness encoding failed")?;
    super::super::audit::write_private(&directory, "selection-witness.json", &bytes)
        .map_err(|_| "witness publication/readback failed")?;
    Ok(witness_root.join("selection-witness.json"))
}

pub(super) fn fixed_witness_paths(
    parent: &std::path::Path,
    development_root: &std::path::Path,
    selection_root: &std::path::Path,
    witness_root: &std::path::Path,
) -> Result<(), String> {
    if development_root != parent.join("partition-development")
        || selection_root != parent.join("partition-selection")
        || witness_root != parent.join("selection-witness")
    {
        return Err("witness private paths differ from fixed campaign layout".to_string());
    }
    Ok(())
}
