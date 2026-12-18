//! Owner-private custody for the model-free committed-input certificate.

use super::*;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

#[path = "custody/manifest.rs"]
pub(crate) mod manifest;

/// Compare immutable committed cohorts without opening or creating campaign custody.
pub fn check_source_disjointness() -> Result<String, Box<dyn std::error::Error>> {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root unavailable")?;
    let expected = expected_receipt_bytes(checkout)?;
    Ok(blake3::hash(&expected).to_hex().to_string())
}

fn canonical_parent(parent: &std::path::Path) -> bool {
    parent.parent() == Some(std::path::Path::new("<home>/scratch"))
        && parent.file_name() == Some(std::ffi::OsStr::new(CAMPAIGN_ID))
}

fn checked_parent(
    parent: &std::path::Path,
    checkout: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let metadata = std::fs::symlink_metadata(parent)?;
    if !parent.is_absolute() || !canonical_parent(parent) {
        return Err("private certificate parent is not canonical and isolated".into());
    }
    if std::fs::canonicalize(parent)?.as_path() != parent {
        return Err("private certificate parent is not canonical and isolated".into());
    }
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("private certificate parent is not canonical and isolated".into());
    }
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o777 != 0o700 {
        return Err("private certificate parent is not canonical and isolated".into());
    }
    if parent.starts_with(std::fs::canonicalize(checkout)?) {
        return Err("private certificate parent is not canonical and isolated".into());
    }
    Ok(())
}

pub(super) fn read_receipt(path: &std::path::Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // Linux O_NOFOLLOW, in addition to the checked private parent and file mode.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000) // Linux O_NOFOLLOW | O_NONBLOCK
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.uid() != rustix::process::geteuid().as_raw() {
        return Err("private source certificate metadata changed".into());
    }
    if metadata.mode() & 0o777 != 0o600 || metadata.nlink() != 1 {
        return Err("private source certificate metadata changed".into());
    }
    if metadata.len() > 4096 {
        return Err("private source certificate metadata changed".into());
    }
    let capacity = usize::try_from(metadata.len())?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(4097).read_to_end(&mut bytes)?;
    if bytes.len() != capacity {
        return Err("private source certificate changed during read".into());
    }
    Ok(bytes)
}

fn lowercase_hex(value: Option<&str>, bytes_len: usize) -> bool {
    value.is_some_and(|value| {
        value.len() == bytes_len
            && value
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    })
}

fn clock_identity_valid(
    clock: &serde_json::Value,
    parent: &std::path::Path,
    checkout: &std::path::Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    let object = clock.as_object().ok_or("campaign clock is not an object")?;
    let keys = [
        "schema",
        "campaign_id",
        "canonical_parent",
        "source_commit",
        "source_tree_oid",
        "python_executable",
        "boot_id",
        "start_boottime_ns",
        "start_wall_unix_ns",
        "watchdog_unit",
        "source_certificate_tag_oid",
        "source_certificate_binary_sha256",
        "source_certificate_cli",
        "source_build_manifest_sha256",
    ];
    let head_bytes = git_output(checkout, &["rev-parse", "--verify", "HEAD"])?;
    let head = std::str::from_utf8(&head_bytes)?.trim();
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    let tag = object
        .get("source_certificate_tag_oid")
        .and_then(serde_json::Value::as_str);
    let binary = object
        .get("source_certificate_binary_sha256")
        .and_then(serde_json::Value::as_str);
    let build = object
        .get("source_build_manifest_sha256")
        .and_then(serde_json::Value::as_str);
    let watchdog = object
        .get("watchdog_unit")
        .and_then(serde_json::Value::as_str);
    Ok(object.len() == keys.len()
        && keys.iter().all(|key| object.contains_key(*key))
        && clock["schema"] == "neural-stream.summary-zoom-campaign-clock.v1"
        && clock["campaign_id"] == CAMPAIGN_ID
        && clock["canonical_parent"] == parent.to_str().ok_or("parent encoding invalid")?
        && clock["source_commit"] == head
        && clock["source_tree_oid"] == super::freeze::tree_oid(checkout, head)?
        && clock["boot_id"] == boot.trim()
        && object
            .get("python_executable")
            .and_then(serde_json::Value::as_str)
            == Some(crate::summary_zoom::synthetic::model::PYTHON_PATH)
        && std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE)
            .join("target/cargo/debug/summary-zoom-source-certificate")
            .to_str()
            .is_some_and(|expected| {
                object
                    .get("source_certificate_cli")
                    .and_then(serde_json::Value::as_str)
                    == Some(expected)
            })
        && lowercase_hex(tag, 40)
        && lowercase_hex(binary, 64)
        && lowercase_hex(build, 64)
        && watchdog.is_some_and(|value| {
            value
                .strip_prefix("ns-summary-zoom-watch-")
                .and_then(|suffix| suffix.strip_suffix(".service"))
                .is_some_and(|nonce| lowercase_hex(Some(nonce), 24))
        }))
}

fn clock_time_valid(
    clock: &serde_json::Value,
    issue: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let now_boottime_ns = crate::summary_zoom::synthetic::clock::boottime_now_ns()?;
    let now_wall_unix_ns = crate::summary_zoom::synthetic::clock::wall_unix_ns()?;
    let start_boottime_ns = clock
        .get("start_boottime_ns")
        .and_then(serde_json::Value::as_u64);
    let start_wall_unix_ns = clock
        .get("start_wall_unix_ns")
        .and_then(serde_json::Value::as_u64);
    Ok(start_boottime_ns.is_some_and(|value| {
        value > 0
            && u128::from(value) <= now_boottime_ns
            && (!issue || now_boottime_ns.saturating_sub(u128::from(value)) < 39_600_000_000_000)
    }) && start_wall_unix_ns
        .is_some_and(|value| value > 0 && u128::from(value) <= now_wall_unix_ns))
}

pub(super) fn claimed_clock(
    parent: &std::path::Path,
    checkout: &std::path::Path,
    issue: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if issue {
        let mut names = std::fs::read_dir(parent)?;
        let is_only_clock = matches!(
            names.next().transpose()?,
            Some(entry) if entry.file_name() == "campaign-clock.json"
        ) && names.next().transpose()?.is_none();
        if !is_only_clock {
            return Err("certificate issuance requires the sole first clock claim".into());
        }
    }
    let bytes = read_receipt(&parent.join("campaign-clock.json"))?;
    let clock: serde_json::Value = serde_json::from_slice(&bytes)?;
    // A repeated key would let the last value win while the length check sees
    // one key, so the clock must be its own canonical encoding.
    if !clock_encoding_is_exact(&bytes, &clock) {
        return Err("campaign clock is not the sole live source-bound claim".into());
    }
    if !clock_identity_valid(&clock, parent, checkout)? || !clock_time_valid(&clock, issue)? {
        return Err("campaign clock is not the sole live source-bound claim".into());
    }
    Ok(())
}

/// Issue once, or freshly authenticate the same private certificate before import.
///
/// Neither mode creates the canonical parent, opens model outputs, nor computes
/// any final labels. Success returns the BLAKE3 of exact private receipt bytes.
pub fn source_certificate(
    parent: &std::path::Path,
    issue: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root unavailable")?;
    checked_parent(parent, checkout)?;
    claimed_clock(parent, checkout, issue)?;
    let clock_bytes = read_receipt(&parent.join("campaign-clock.json"))?;
    let clock: serde_json::Value = serde_json::from_slice(&clock_bytes)?;
    manifest::verified_build_claim(checkout, &clock)?;
    let expected = expected_receipt_bytes(checkout)?;
    if expected.len() > 4096 {
        return Err("source certificate exceeds private receipt bound".into());
    }
    let path = parent.join(CERTIFICATE_NAME);
    if issue {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(&expected)?;
        file.sync_all()?;
        std::fs::File::open(parent)?.sync_all()?;
    }
    if read_receipt(&path)? != expected {
        return Err("private source certificate differs from committed inputs".into());
    }
    Ok(blake3::hash(&expected).to_hex().to_string())
}

/// Whether `bytes` are exactly the canonical encoding of `clock`, so no key is
/// repeated: `serde_json::Value` keeps only the last value of a repeated key
/// while the identity check counts distinct keys.
fn clock_encoding_is_exact(bytes: &[u8], clock: &serde_json::Value) -> bool {
    serde_json::to_vec(clock).is_ok_and(|encoded| encoded == bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_that_repeats_a_key_is_not_its_own_encoding() {
        let canonical = br#"{"schema":"s","boot_id":"b"}"#;
        let forged = br#"{"schema":"forged","schema":"s","boot_id":"b"}"#;
        let clock: serde_json::Value = serde_json::from_slice(canonical).expect("canonical clock");
        assert!(clock_encoding_is_exact(canonical, &clock));
        let parsed: serde_json::Value = serde_json::from_slice(forged).expect("forged clock");
        assert_eq!(parsed, clock, "the repeated key resolves to the last value");
        assert!(!clock_encoding_is_exact(forged, &parsed));
    }

    // A FIFO at the receipt path must be refused at once: a blocking open
    // would hang certificate issuance and FINAL sealing. A blocked reader
    // cannot be cancelled, so a late deadline opens a writer to release it and
    // then fails: the test reports the regression instead of hanging.
    #[test]
    fn a_fifo_receipt_is_refused_without_blocking() {
        let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
            .join(".cache")
            .join(format!("ns-fifo-receipt-{}", std::process::id()));
        let _ = std::fs::remove_file(&root);
        rustix::fs::mkfifoat(
            rustix::fs::CWD,
            &root,
            rustix::fs::Mode::from_raw_mode(0o600),
        )
        .expect("FIFO");
        let path = root.clone();
        let reader = std::thread::spawn(move || read_receipt(&path).is_err());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !reader.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !reader.is_finished() {
            let released = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(0o4000 | 0o2000000) // O_NONBLOCK | O_CLOEXEC
                .open(&root);
            let refused = reader.join().expect("reader thread");
            let _ = std::fs::remove_file(&root);
            panic!(
                "read_receipt blocked on a FIFO without a writer; released: {released:?}, refused: {refused}"
            );
        }
        assert!(
            reader.join().expect("reader thread"),
            "a FIFO is not a private receipt"
        );
        std::fs::remove_file(&root).expect("remove FIFO");
    }
}
