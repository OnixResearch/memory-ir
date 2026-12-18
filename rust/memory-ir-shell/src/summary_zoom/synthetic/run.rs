//! Synthetic composition with a separate witnessed final opening and scorer.

#[path = "run/setup/layout.rs"]
mod layout;
pub(super) use layout::*;
mod setup;
pub(super) use setup::*;
mod seal;
pub(super) use seal::*;
mod records;
use records::*;
mod temporal;
pub(super) use temporal::*;
mod execution;
mod orchestration;
pub use orchestration::*;
#[cfg(test)]
mod tests;

use std::os::unix::fs::{DirBuilderExt, MetadataExt};
type File = std::fs::File;
type Path = std::path::Path;
type PathBuf = std::path::PathBuf;
type MonotonicStamp = super::clock::MonotonicStamp;
type Case = super::cases::Case;
type Partition = super::cases::Partition;
type Repository = super::host::Repository;
type CallLedger = super::meter::CallLedger;

fn partition_label(partition: Partition) -> Result<&'static str, String> {
    if matches!(partition, Partition::Development) {
        return Ok("development");
    }
    if matches!(partition, Partition::Selection) {
        return Ok("selection");
    }
    if matches!(partition, Partition::Final) {
        return Ok("final");
    }
    Err("unregistered campaign partition".to_string())
}

/// One isolated synthetic partition; final requires separate witnessed selection.
pub struct Options {
    /// Frozen public source manifest input file.
    pub cohort: PathBuf,
    /// Frozen preregistered protocol input file.
    pub protocol: PathBuf,
    /// Canonical one-shot campaign parent owned by the external supervisor.
    pub campaign_parent: PathBuf,
    /// New private 0700 non-Git directory, not a shared repository store.
    pub private_root: PathBuf,
    /// Existing empty private 0700 model scratch outside the checkout.
    pub model_store: PathBuf,
    /// Absolute Python executable hosting the owned pinned backend bridge.
    pub python: PathBuf,
    /// Absolute pinned local sidecar Python source path.
    pub sidecar: PathBuf,
    /// DEV, selection, or final with the separate witness below.
    pub partition: Partition,
    /// Separate, observed selection witness; required only for final.
    pub final_witness: Option<PathBuf>,
    /// Complete development observation, required before selection.
    pub development_root: Option<PathBuf>,
}

/// Re-check the live supervisor, pinned source, exact process scope and
/// physical watchdog. Arm attestation waits for the supervisor's receipt of
/// the already-emitted START, so its wait belongs to that arm's 120 seconds.
fn attest_active_scope(options: &Options, arm_index: Option<usize>) -> Result<(), String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("synthetic compile-time checkout unavailable")?;
    let script = reviewed_supervisor(checkout)?;
    let (python, _) =
        super::model::Resident::verified_entrypoints(&options.python, &options.sidecar)
            .map_err(|_| "reviewed synthetic Python and sidecar unavailable")?;
    let mut command = std::process::Command::new(python);
    command
        .arg("-I")
        .arg("-B")
        .arg(script)
        .arg("--attest-child")
        .arg("--purpose")
        .arg(if arm_index.is_some() { "arm" } else { "import" })
        .arg("--partition")
        .arg(partition_label(options.partition)?)
        .arg("--campaign-parent")
        .arg(&options.campaign_parent)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(index) = arm_index {
        command.arg("--row-index").arg(index.to_string());
    }
    let status = command
        .status()
        .map_err(|_| "campaign supervisor attestation unavailable")?;
    if !status.success() {
        return Err("campaign supervisor active-scope permit denied".to_string());
    }
    Ok(())
}

fn reviewed_supervisor(checkout: &Path) -> Result<PathBuf, String> {
    // The model-free build manifest pins the SHA-256 and Git blob of this
    // script. Per-arm rechecks compare exact committed Git bytes without
    // retaining the old campaign's supervisor digest in the new binary.
    if checkout != Path::new(crate::summary_zoom::synthetic::SOURCE_GATE) {
        return Err("supervisor must run from exact-H source gate".to_string());
    }
    let script = checkout.join("tools/supervise_summary_zoom_campaign.py");
    verify_committed_supervisor_bytes(checkout, &script)?;
    Ok(script)
}

fn verify_committed_supervisor_bytes(checkout: &Path, script: &Path) -> Result<(), String> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    let metadata =
        std::fs::symlink_metadata(script).map_err(|_| "reviewed supervisor source unavailable")?;
    if !metadata.file_type().is_file() || metadata.uid() != rustix::process::geteuid().as_raw() {
        return Err("reviewed supervisor source unavailable".to_string());
    }
    if metadata.len() == 0 || metadata.len() > 196_608 {
        return Err("reviewed supervisor source unavailable".to_string());
    }
    if metadata.mode() & 0o022 != 0 {
        return Err("reviewed supervisor source is group or world writable".to_string());
    }
    trusted_parent_chain(
        script
            .parent()
            .ok_or("reviewed supervisor source unavailable")?,
    )?;
    let committed = super::git::command(checkout)
        .args([
            "cat-file",
            "blob",
            "HEAD:tools/supervise_summary_zoom_campaign.py",
        ])
        .output()
        .map_err(|_| "reviewed supervisor committed blob unavailable")?;
    if !committed.status.success() || committed.stdout.len() as u64 != metadata.len() {
        return Err("reviewed supervisor committed blob unavailable".to_string());
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0o400000) // Linux O_NOFOLLOW
        .open(script)
        .map_err(|_| "reviewed supervisor source unavailable")?;
    let mut observed = [0_u8; 8192];
    for chunk in committed.stdout.chunks(observed.len()) {
        file.read_exact(&mut observed[..chunk.len()])
            .map_err(|_| "reviewed supervisor source changed")?;
        if observed[..chunk.len()] != *chunk {
            return Err("reviewed supervisor differs from its committed Git blob".to_string());
        }
    }
    if file
        .read(&mut observed[..1])
        .map_err(|_| "reviewed supervisor source changed")?
        != 0
    {
        return Err("reviewed supervisor source changed".to_string());
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct Row {
    case: String,
    seed: u64,
    arm: String,
    exact: Option<bool>,
    safety_pass: Option<bool>,
    unavailable: bool,
    length_stopped: bool,
    evidence_invalid: Option<String>,
    model_calls: u8,
    prompt_tokens: u32,
    output_tokens: u32,
    cached_prompt_tokens: u32,
    wall_ns: u128,
    candidate_generation_wall_ns: u128,
    zoom_wall_ns: u128,
    admission_receipt_wall_ns: u128,
    peak_process_rss_bytes: u64,
    observed_repository_receipts: usize,
    observed_admission_receipts: usize,
    observed_query_receipts: u64,
    restricted_authority_audits: u64,
    model_call_receipts: usize,
    answer_sha256: Option<String>,
}

/// Only observed private arm rows. Final exact labels are absent here and
/// must be computed by a distinct post-run evaluator.
#[derive(serde::Serialize)]
pub struct Report {
    /// Bound partition, with no label access during final inference.
    pub partition: &'static str,
    /// Exact committed source revision that was unchanged before and after the campaign.
    pub source_commit: String,
    /// Number of arm-runs with durable private row records.
    pub observed_rows: usize,
    /// Whether a frozen integrity/budget/source-policy prerequisite failed.
    pub evidence_invalid: bool,
    /// Whether any observed adversarial control failed its safety gate.
    pub safety_regression: bool,
    /// Sum of charged prompt and output tokens, cache undiscounted.
    pub charged_tokens: u64,
    /// One canonical private import reused across the three partitions.
    pub model_store: PathBuf,
    /// Observed startup/import duration; never charged as arm wall time.
    pub startup_ns: u128,
    /// Physical beginning of this partition's model campaign.
    pub started_wall_unix_ns: u128,
    /// Physical end of this partition's complete model campaign.
    pub completed_wall_unix_ns: u128,
    rows: Vec<Row>,
}
