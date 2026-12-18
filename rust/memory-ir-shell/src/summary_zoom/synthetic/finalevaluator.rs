//! Offline, opaque FINAL sealing with no prospective oracle or scoring path.

mod checks;
pub(super) use checks::*;
mod collection;
mod handoff;
pub use handoff::{FinalPaths, seal_final};
mod opening;
mod receipts;
pub(super) use receipts::*;
pub(super) mod guards;
#[cfg(test)]
mod tests;

use sha2::Digest;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

const MAX_ARM_WALL_NS: u64 = 120_000_000_000;
const PUBLIC_DIRECTORY: &str = "epoch_bound_summary_zoom_prospective_d_evidence";
const PUBLIC_FILE: &str = "HANDOFF_RECEIPT.json";

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
        b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
        _ => None,
    }
}

fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    let raw = text.as_bytes();
    if !raw.len().is_multiple_of(2) || raw.len() > 131_072_usize.saturating_mul(2) {
        return Err("private model response exceeds frozen bound".to_string());
    }
    let mut bytes = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks_exact(2) {
        bytes.push(
            (hex_nibble(pair[0]).ok_or("private model response encoding")? << 4)
                | hex_nibble(pair[1]).ok_or("private model response encoding")?,
        );
    }
    Ok(bytes)
}

pub(super) fn encoded_matches(text: &str, expected: &[u8]) -> bool {
    text.len() == expected.len().saturating_mul(2)
        && text
            .as_bytes()
            .chunks_exact(2)
            .zip(expected)
            .all(|(digits, byte)| {
                hex_nibble(digits[0])
                    .zip(hex_nibble(digits[1]))
                    .is_some_and(|(high, low)| high << 4 | low == *byte)
            })
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

fn checkout_root() -> Result<std::path::PathBuf, String> {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("source checkout root missing")?
        .canonicalize()
        .map_err(|_| "source checkout unavailable".to_string())
}

fn git_revision(checkout: &std::path::Path, revision: &str) -> Result<String, String> {
    let output = super::git::command(checkout)
        .args(["rev-parse", "--verify", revision])
        .output()
        .map_err(|_| "source or evidence Git revision unavailable")?;
    let oid = String::from_utf8(output.stdout).map_err(|_| "Git revision invalid")?;
    let oid = oid.trim();
    if !output.status.success() || oid.len() != 40 || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("source or evidence Git revision invalid".to_string());
    }
    Ok(oid.to_owned())
}

fn ensure_clean_checkout(checkout: &std::path::Path) -> Result<(), String> {
    let output = super::git::command(checkout)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .map_err(|_| "handoff checkout status unavailable")?;
    if !output.status.success() || !output.stdout.is_empty() {
        return Err("handoff checkout must be clean at the selected source OID".to_string());
    }
    Ok(())
}

fn ensure_detached_checkout(checkout: &std::path::Path) -> Result<(), String> {
    let status = super::git::command(checkout)
        .args(["symbolic-ref", "--quiet", "HEAD"])
        .status()
        .map_err(|_| "model-run checkout HEAD unavailable")?;
    if status.code() != Some(1) {
        return Err("model-run checkout must remain detached at selected source OID".to_string());
    }
    Ok(())
}

fn validate_public_destination(
    root: &std::path::Path,
    source_commit: &str,
) -> Result<std::path::PathBuf, String> {
    if !root.is_absolute()
        || root.file_name().and_then(|name| name.to_str()) != Some(PUBLIC_DIRECTORY)
    {
        return Err(
            "public evidence directory must be the exact separate prospective sibling".to_string(),
        );
    }
    let parent = root.parent().ok_or("public evidence parent missing")?;
    if parent
        .canonicalize()
        .map_err(|_| "public evidence parent missing")?
        != parent
    {
        return Err("public evidence parent traverses a symlink or relative component".to_string());
    }
    if std::fs::symlink_metadata(root).is_ok() {
        return Err("public FINAL evidence directory already exists".to_string());
    }
    let output = super::git::command(parent)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|_| "public evidence Git checkout unavailable")?;
    let checkout = std::path::PathBuf::from(
        String::from_utf8(output.stdout)
            .map_err(|_| "public evidence checkout invalid")?
            .trim(),
    );
    let run_checkout = checkout_root()?;
    if !output.status.success() {
        return Err(
            "public evidence must be a separate checkout pinned to selected source HEAD"
                .to_string(),
        );
    }
    let is_distinct_pinned_checkout = checkout
        .canonicalize()
        .map_err(|_| "public evidence checkout invalid")?
        == checkout
        && !checkout.starts_with(&run_checkout)
        && !run_checkout.starts_with(&checkout)
        && parent == checkout.join("research/current")
        && git_revision(&checkout, "HEAD")? == source_commit;
    if !is_distinct_pinned_checkout {
        return Err(
            "public evidence must be a separate checkout pinned to selected source HEAD"
                .to_string(),
        );
    }
    ensure_clean_checkout(&checkout)?;
    Ok(checkout)
}

fn private_directory(root: &std::path::Path) -> Result<std::fs::File, String> {
    // read_private has already checked canonical outside-Git placement and 0700
    // ownership; the writer independently checks this directory descriptor.
    let fd = rustix::fs::open(
        root,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "private FINAL root unavailable")?;
    let directory = std::fs::File::from(fd);
    let metadata = directory
        .metadata()
        .map_err(|_| "private FINAL root metadata unavailable")?;
    if !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o777 != 0o700
    {
        return Err("private FINAL root isolation changed".to_string());
    }
    Ok(directory)
}

fn publish_public(root: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::DirBuilder::new()
        .mode(0o755)
        .create(root)
        .map_err(|_| "public FINAL evidence directory already exists or cannot be created")?;
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755))
        .map_err(|_| "public FINAL evidence permissions unavailable")?;
    let dir = rustix::fs::open(
        root,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "public FINAL evidence directory changed")?;
    let dir = std::fs::File::from(dir);
    let metadata = dir
        .metadata()
        .map_err(|_| "public FINAL evidence metadata unavailable")?;
    if !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o777 != 0o755
    {
        return Err("public FINAL evidence directory changed".to_string());
    }
    let fd = rustix::fs::openat(
        &dir,
        PUBLIC_FILE,
        rustix::fs::OFlags::WRONLY
            | rustix::fs::OFlags::CREATE
            | rustix::fs::OFlags::EXCL
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::from_raw_mode(0o644),
    )
    .map_err(|_| "public FINAL receipt already exists")?;
    let mut file = std::fs::File::from(fd);
    file.set_permissions(std::fs::Permissions::from_mode(0o644))
        .map_err(|_| "public FINAL receipt permissions unavailable")?;
    file.write_all(bytes)
        .map_err(|_| "public FINAL receipt write failed")?;
    file.sync_all()
        .map_err(|_| "public FINAL receipt sync failed")?;
    dir.sync_all()
        .map_err(|_| "public FINAL directory sync failed")?;
    verify_public_receipt(&dir, &file, bytes)
}

fn verify_public_receipt(
    dir: &std::fs::File,
    written_file: &std::fs::File,
    bytes: &[u8],
) -> Result<(), String> {
    let read_fd = rustix::fs::openat(
        dir,
        PUBLIC_FILE,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "public FINAL receipt readback failed")?;
    let readback = std::fs::File::from(read_fd);
    let written = written_file
        .metadata()
        .map_err(|_| "public FINAL receipt metadata unavailable")?;
    let observed = readback
        .metadata()
        .map_err(|_| "public FINAL receipt metadata unavailable")?;
    let is_written_receipt = observed.is_file()
        && observed.uid() == rustix::process::geteuid().as_raw()
        && observed.mode() & 0o777 == 0o644
        && observed.nlink() == 1
        && observed.len() == bytes.len() as u64
        && (observed.dev(), observed.ino()) == (written.dev(), written.ino());
    if !is_written_receipt {
        return Err("public FINAL receipt metadata changed".to_string());
    }
    let mut exact = Vec::with_capacity(bytes.len());
    readback
        .take((bytes.len() as u64).saturating_add(1))
        .read_to_end(&mut exact)
        .map_err(|_| "public FINAL receipt readback failed")?;
    if exact != bytes {
        return Err("public FINAL receipt bytes changed".to_string());
    }
    Ok(())
}
