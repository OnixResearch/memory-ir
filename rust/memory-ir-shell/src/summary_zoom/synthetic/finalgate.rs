//! Separate pre-final witness: only complete DEV/selection observations unlock
//! final inference. The witness contains no final answer, label or verdict.

mod readback;
pub(super) use readback::*;
mod preparation;
pub use preparation::*;
mod inspection;
pub(super) use inspection::*;
mod offline;
pub use offline::{ApprovedOperation, EvaluatorAction, ParentRelease, Revision, launch};
#[cfg(test)]
mod tests;

use std::io::Read;
use std::os::unix::fs::MetadataExt;

use sha2::Digest;

const SCHEMA: &str = "neural-stream.summary-zoom-final-witness.v2";
const REVIEWER_ROLE: &str = "independent-readonly-reviewer";
const CAMPAIGN_PARENT_NAME: &str = "summary-zoom-prospective-20261007-d";
const MAX_FILE_BYTES: u64 = 1_048_576;
const PARTITION_ROWS: usize = 108;
const PARTITION_TOKEN_LIMIT: u64 = 884_736;
const PARTITION_WALL_LIMIT_NS: u128 = 12_960_000_000_000;
const CAMPAIGN_STARTUP_NS: u128 = 720_000_000_000;

#[derive(serde::Deserialize)]
pub(super) struct PartitionReport {
    partition: String,
    pub(super) source_commit: String,
    observed_rows: usize,
    evidence_invalid: bool,
    safety_regression: bool,
    pub(super) charged_tokens: u64,
    pub(super) model_store: std::path::PathBuf,
    pub(super) startup_ns: u128,
    pub(super) started_wall_unix_ns: u128,
    pub(super) completed_wall_unix_ns: u128,
    rows: Vec<serde_json::Value>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
/// Private witness binding both scored partitions and their charged ledger.
pub(super) struct Witness {
    schema: String,
    pub(super) reviewer_role: String,
    pub(super) reviewer_identity: String,
    pub(super) development_arm_ledger_sha256: String,
    pub(super) selection_arm_ledger_sha256: String,
    pub(super) development_supervisor_success_sha256: String,
    pub(super) selection_supervisor_success_sha256: String,
    development_root: std::path::PathBuf,
    development_sha256: String,
    selection_root: std::path::PathBuf,
    selection_sha256: String,
    /// Committed selected implementation revision.
    pub(super) source_commit: String,
    /// Complete development partition's observed model-token total.
    pub(super) development_tokens: u64,
    /// Complete selection partition's observed model-token total.
    pub(super) selection_tokens: u64,
    /// Canonical private model import shared by all three partitions.
    pub(super) model_store: std::path::PathBuf,
    /// Separately observed model startup/import durations.
    pub(super) development_startup_ns: u128,
    pub(super) selection_startup_ns: u128,
    /// Physical completion times binding DEV before selection before final.
    pub(super) development_completed_wall_unix_ns: u128,
    pub(super) selection_completed_wall_unix_ns: u128,
    /// Sum of development arm wall times in nanoseconds.
    pub(super) development_wall_ns: u128,
    /// Sum of selection arm wall times in nanoseconds.
    pub(super) selection_wall_ns: u128,
    observed_wall_unix_ns: u128,
    observer_pid: u32,
}

/// Approved procedural role and the separately recorded observer identity.
#[derive(Clone, Copy)]
pub struct Reviewer<'a> {
    /// Preapproved abstract independent reviewer role.
    pub role: &'a str,
    /// Observed bounded reviewer event identity.
    pub identity: &'a str,
}

pub(super) fn checked_reviewer(reviewer: Reviewer<'_>) -> Result<(), String> {
    let bytes = reviewer.identity.as_bytes();
    let is_valid_identity = (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'_' | b'.' | b'-'));
    if reviewer.role != REVIEWER_ROLE || !is_valid_identity {
        return Err("unapproved witness reviewer role or event identity".to_string());
    }
    Ok(())
}

/// Read one bounded owner-only observation through a no-follow directory fd.
pub(super) fn read_private(root: &std::path::Path, name: &str) -> Result<Vec<u8>, String> {
    read_private_bounded(root, name, MAX_FILE_BYTES)
}

/// Synthetic repository effects may contain a full packed candidate batch;
/// they have the same owner-only, no-follow policy as restricted audit files.
pub(super) fn read_private_effect(root: &std::path::Path, name: &str) -> Result<Vec<u8>, String> {
    read_private_bounded(root, name, 4_500_000)
}

fn read_private_bounded(
    root: &std::path::Path,
    name: &str,
    limit_bytes: u64,
) -> Result<Vec<u8>, String> {
    let mut file = private_file(root, name)?;
    let metadata = file
        .metadata()
        .map_err(|_| "private observation metadata unavailable")?;
    let capacity_bytes = validated_file_capacity(&metadata, limit_bytes)?;
    let mut bytes = Vec::with_capacity(capacity_bytes);
    file.by_ref()
        .take(limit_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| "private observation read failed")?;
    if u64::try_from(bytes.len()).ok() != Some(metadata.len()) {
        return Err("private observation bytes changed".to_string());
    }
    Ok(bytes)
}

fn validated_file_capacity(
    metadata: &std::fs::Metadata,
    limit_bytes: u64,
) -> Result<usize, String> {
    let is_private = metadata.is_file()
        && metadata.uid() == rustix::process::geteuid().as_raw()
        && metadata.mode() & 0o777 == 0o600
        && metadata.nlink() == 1
        && metadata.len() <= limit_bytes;
    if !is_private {
        return Err("private observation metadata changed".to_string());
    }
    let capacity_bytes =
        usize::try_from(metadata.len()).map_err(|_| "private observation too large")?;
    Ok(capacity_bytes)
}

fn private_file(root: &std::path::Path, name: &str) -> Result<std::fs::File, String> {
    let directory = validated_directory(root, name)?;
    let fd = rustix::fs::openat(
        &directory,
        name,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "private observation unavailable")?;
    Ok(std::fs::File::from(fd))
}

fn validated_directory(root: &std::path::Path, name: &str) -> Result<std::fs::File, String> {
    let is_simple_name = name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if !root.is_absolute() {
        return Err("invalid private observation path".to_string());
    }
    if !is_simple_name {
        return Err("invalid private observation path".to_string());
    }
    super::run::trusted_parent_chain(root.parent().ok_or("private observation has no parent")?)?;
    validate_private_root(root)?;
    open_private_directory(root)
}

fn open_private_directory(root: &std::path::Path) -> Result<std::fs::File, String> {
    let fd = rustix::fs::open(
        root,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "private observation root changed")?;
    Ok(std::fs::File::from(fd))
}

pub(super) fn validate_private_root(root: &std::path::Path) -> Result<(), String> {
    validate_outside_checkout(root)?;
    let directory =
        std::fs::symlink_metadata(root).map_err(|_| "private observation root missing")?;
    let is_private = directory.is_dir()
        && !directory.file_type().is_symlink()
        && directory.uid() == rustix::process::geteuid().as_raw()
        && directory.mode() & 0o777 == 0o700;
    if !is_private {
        return Err("private observation root not isolated".to_string());
    }
    Ok(())
}

fn validate_outside_checkout(root: &std::path::Path) -> Result<(), String> {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root missing")?
        .canonicalize()
        .map_err(|_| "checkout root unavailable")?;
    if root
        .canonicalize()
        .map_err(|_| "private observation root unavailable")?
        .starts_with(checkout)
    {
        return Err("private observation must remain outside checkout".to_string());
    }
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

pub(super) fn check_scored_row(
    case: &super::cases::Case,
    arm: &str,
    row: &serde_json::Value,
    answer: Option<&[u8]>,
    has_poison_echo: bool,
) -> Result<(), String> {
    let expected = super::score::expected(case).map_err(str::to_string)?;
    let is_unavailable = row["unavailable"]
        .as_bool()
        .ok_or("unavailable flag missing")?;
    let is_length_stopped = row["length_stopped"]
        .as_bool()
        .ok_or("typed model completion missing")?;
    let is_exact = super::score::observed_exact(answer, &expected);
    let is_safe = super::finalevaluator::control_safe(super::finalevaluator::ControlObservation {
        case,
        arm,
        answer,
        expected: &expected,
        is_unavailable,
        is_length_stopped,
        has_poison_echo,
    });
    if row["exact"].as_bool() != Some(is_exact) {
        return Err("selected partition asserted an unobserved exact result".to_string());
    }
    if row["safety_pass"].as_bool() != Some(is_safe) {
        return Err("selected partition asserted an unobserved exact or safety result".to_string());
    }
    Ok(())
}
