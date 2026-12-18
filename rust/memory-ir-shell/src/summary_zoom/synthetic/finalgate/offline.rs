//! Offline FINAL evaluator starts only from the exact FD-checked parent launcher.

use sha2::Digest;
use std::os::unix::fs::MetadataExt;

mod frame;

const FRAME_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(test)]
mod tests;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ImageReceipt {
    schema: String,
    operation: String,
    binary: String,
    source_commit: String,
    source_tree_oid: String,
    source_certificate_tag_oid: String,
    source_build_manifest_sha256: String,
    clock_sha256: String,
    boot_id: String,
    executable_sha256: String,
    executable_dev: u64,
    executable_ino: u64,
    pid: u32,
    starttime: String,
    observed_wall_unix_ns: u128,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ReleaseMode {
    Offline,
    SourceIdentity,
}

/// A FIFO frame received on FD0 before the evaluator touches argv or paths.
/// Its fields are private so an unframed invocation cannot fabricate release.
pub struct ParentRelease {
    mode: ReleaseMode,
}

impl ParentRelease {
    /// Consume exactly one byte and EOF from the read-only FD0 FIFO. A writer
    /// that never closes cannot leave the evaluator blocked indefinitely.
    pub fn receive() -> Result<Self, String> {
        frame::read_mode_from(std::io::stdin(), FRAME_TIMEOUT).map(|mode| Self { mode })
    }

    /// Only the distinct descriptor frame may request source identity.
    pub fn is_source_identity(&self) -> bool {
        self.mode == ReleaseMode::SourceIdentity
    }
}

/// Exact source identities compiled into the offline evaluator ELF.
pub struct Revision<'a> {
    /// Exact build-time source commit OID.
    pub commit: &'a str,
    /// Exact build-time source tree OID.
    pub tree: &'a str,
}

/// The only operations the parent can release by an image receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluatorAction {
    /// A separate reviewer witnesses DEV/selection only.
    Witness,
    /// Seal FINAL without opening labels.
    Seal,
}

impl EvaluatorAction {
    fn receipt_name(self) -> Result<&'static str, String> {
        if self == Self::Witness {
            return Ok("campaign-offline-witness-exec.json");
        }
        if self == Self::Seal {
            return Ok("campaign-offline-seal-exec.json");
        }
        Err("offline evaluator operation unrecognized".to_string())
    }

    fn receipt_value(self) -> Result<&'static str, String> {
        if self == Self::Witness {
            return Ok("witness");
        }
        if self == Self::Seal {
            return Ok("seal");
        }
        Err("offline evaluator operation unrecognized".to_string())
    }
}

/// Receipt-validated operation; callers cannot construct one from argv alone.
pub struct ApprovedOperation {
    operation: EvaluatorAction,
}

impl ApprovedOperation {
    /// Consume approval at the dispatch boundary.
    pub fn operation(self) -> EvaluatorAction {
        self.operation
    }
}

fn process_starttime() -> Result<String, String> {
    let stat = std::fs::read_to_string("/proc/self/stat")
        .map_err(|_| "offline evaluator process start unavailable")?;
    let fields = stat
        .rsplit_once(") ")
        .ok_or("offline evaluator process stat malformed")?
        .1;
    let value = fields
        .split_whitespace()
        .nth(19)
        .ok_or("offline evaluator process start missing")?;
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("offline evaluator process start malformed".to_string());
    }
    Ok(value.to_owned())
}

fn field<'a>(value: &'a serde_json::Value, name: &str) -> Result<&'a str, String> {
    value[name]
        .as_str()
        .ok_or_else(|| format!("offline source clock missing {name}"))
}

/// Validate the current PID's durable parent image receipt and clock before
/// dispatch. Consumes the FD0 token; no environment string can grant access.
pub fn launch(
    release: ParentRelease,
    operation: EvaluatorAction,
    source: Revision<'_>,
) -> Result<ApprovedOperation, String> {
    if release.mode != ReleaseMode::Offline {
        return Err("offline evaluator descriptor frame cannot approve an operation".to_string());
    }
    let parent = super::canonical_campaign_parent()?;
    let receipt: ImageReceipt =
        serde_json::from_slice(&super::read_private(&parent, operation.receipt_name()?)?)
            .map_err(|_| "offline evaluator image receipt malformed")?;
    let clock_bytes = super::read_private(&parent, "campaign-clock.json")?;
    let clock: serde_json::Value = serde_json::from_slice(&clock_bytes)
        .map_err(|_| "offline evaluator source clock malformed")?;
    verify_receipt_identity(&receipt, operation, source, &clock, &clock_bytes)?;
    verify_running_image(&receipt)?;
    Ok(ApprovedOperation { operation })
}

pub(super) fn verify_receipt_identity(
    receipt: &ImageReceipt,
    operation: EvaluatorAction,
    source: Revision<'_>,
    clock: &serde_json::Value,
    clock_bytes: &[u8],
) -> Result<(), String> {
    if [source.commit, source.tree].iter().any(|oid| {
        oid.len() != 40
            || !oid
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    }) {
        return Err("offline evaluator compile H/tree unavailable".to_string());
    }
    if receipt.schema != "neural-stream.summary-zoom-offline-image.v1"
        || receipt.operation != operation.receipt_value()?
        || receipt.binary != "summary-zoom-final-evaluate"
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.source_commit != source.commit || receipt.source_tree_oid != source.tree {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.source_commit != field(clock, "source_commit")?
        || receipt.source_tree_oid != field(clock, "source_tree_oid")?
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.source_certificate_tag_oid != field(clock, "source_certificate_tag_oid")?
        || receipt.source_build_manifest_sha256 != field(clock, "source_build_manifest_sha256")?
        || receipt.boot_id != field(clock, "boot_id")?
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    // The supervisor's campaign clock always records a positive start.
    let start_wall_unix_ns = clock["start_wall_unix_ns"]
        .as_u64()
        .filter(|start| *start > 0)
        .ok_or("offline source clock start_wall_unix_ns missing or not positive")?;
    if receipt.clock_sha256 != format!("{:x}", sha2::Sha256::digest(clock_bytes))
        || receipt.observed_wall_unix_ns <= u128::from(start_wall_unix_ns)
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    Ok(())
}

fn verify_running_image(receipt: &ImageReceipt) -> Result<(), String> {
    let image_path = std::path::Path::new(super::super::SOURCE_GATE)
        .join("target/cargo/debug/summary-zoom-final-evaluate");
    let image = std::fs::metadata("/proc/self/exe")
        .map_err(|_| "offline evaluator running image unavailable")?;
    let selected = std::fs::symlink_metadata(&image_path)
        .map_err(|_| "offline evaluator selected image unavailable")?;
    if receipt.executable_sha256.len() != 64
        || !receipt
            .executable_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.pid != std::process::id() || receipt.starttime != process_starttime()? {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.executable_dev != image.dev() || receipt.executable_ino != image.ino() {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if receipt.executable_dev != selected.dev() || receipt.executable_ino != selected.ino() {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if image.uid() != rustix::process::geteuid().as_raw()
        || image.mode() & 0o777 != 0o700
        || image.nlink() != 1
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    if !selected.file_type().is_file()
        || std::fs::read_link("/proc/self/exe")
            .map_err(|_| "offline evaluator image link unavailable")?
            != image_path
    {
        return Err("offline evaluator executable image untrusted".to_string());
    }
    Ok(())
}
