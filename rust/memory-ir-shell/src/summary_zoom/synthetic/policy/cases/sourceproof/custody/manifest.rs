//! Authenticate the exact-H build manifest and annotated source tag.
//! This catches stale byte-identical pre-D CLIs before certificate issuance.

use sha2::Digest;
use std::io::{Read, Seek};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

#[path = "manifest/physical.rs"]
mod physical;

const TAG: &str = "study-summary-zoom-prospective-source-20261007-d-v2-final";
const MAX_MANIFEST_BYTES: u64 = 16_384;
const BINARIES: [&str; 5] = [
    "summary-zoom-effect-extract",
    "summary-zoom-final",
    "summary-zoom-final-evaluate",
    "summary-zoom-source-certificate",
    "summary-zoom-synthetic",
];
const SCRIPTS: [&str; 3] = [
    "tools/review_summary_zoom_final.py",
    "tools/summary_zoom_ollama_v3.py",
    "tools/supervise_summary_zoom_campaign.py",
];

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildInventory {
    schema: String,
    source_root: String,
    source_commit: String,
    source_tree_oid: String,
    binaries: std::collections::BTreeMap<String, physical::Binary>,
    python_blobs: std::collections::BTreeMap<String, physical::PythonBlob>,
}

fn lower_hex(text: &str, hex_digits: usize) -> bool {
    text.len() == hex_digits
        && text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn field<'a>(clock: &'a serde_json::Value, name: &str) -> Result<&'a str, String> {
    clock
        .get(name)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("source clock {name} missing"))
}

fn git_bytes(checkout: &std::path::Path, args: &[&str]) -> Result<Vec<u8>, String> {
    super::git_output(checkout, args).map_err(|_| "tag-bound Git source unavailable".to_string())
}

fn git_text(checkout: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let bytes = git_bytes(checkout, args)?;
    String::from_utf8(bytes)
        .map(|text| text.trim_end_matches('\n').to_owned())
        .map_err(|_| "tag-bound Git source malformed".to_string())
}

fn sha256(mut file: &std::fs::File) -> Result<String, String> {
    let mut hash = sha2::Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let bytes = file
            .read(&mut buffer)
            .map_err(|_| "tag-bound file read unavailable")?;
        if bytes == 0 {
            break;
        }
        hash.update(&buffer[..bytes]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn owner_private_bytes(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000) // Linux O_NOFOLLOW | O_NONBLOCK
        .open(path)
        .map_err(|_| "source build manifest unavailable")?;
    let metadata = file
        .metadata()
        .map_err(|_| "source build manifest metadata unavailable")?;
    if !metadata.is_file()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o777 != 0o600
    {
        return Err("source build manifest is not a private single-inode file".to_string());
    }
    if metadata.nlink() != 1 || metadata.len() == 0 || metadata.len() > MAX_MANIFEST_BYTES {
        return Err("source build manifest is not a private single-inode file".to_string());
    }
    let capacity_bytes = usize::try_from(metadata.len())
        .map_err(|_| "source build manifest is not a private single-inode file")?;
    let mut bytes = Vec::with_capacity(capacity_bytes);
    file.take(MAX_MANIFEST_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| "source build manifest read unavailable")?;
    if bytes.len() as u64 != metadata.len() {
        return Err("source build manifest changed during read".to_string());
    }
    Ok(bytes)
}

fn verified_tag(
    checkout: &std::path::Path,
    tag_oid: &str,
    claim: &SourceClaim<'_>,
) -> Result<(), String> {
    if !lower_hex(tag_oid, 40)
        || !lower_hex(claim.certificate_sha256, 64)
        || !lower_hex(claim.manifest_sha256, 64)
    {
        return Err("source certificate tag claim invalid".to_string());
    }
    if git_text(
        checkout,
        &["rev-parse", "--verify", &format!("refs/tags/{TAG}")],
    )? != tag_oid
    {
        return Err("source certificate tag claim invalid".to_string());
    }
    let raw = git_bytes(checkout, &["cat-file", "tag", tag_oid])?;
    let text = String::from_utf8(raw).map_err(|_| "source certificate tag malformed")?;
    let (headers, message) = text
        .split_once("\n\n")
        .ok_or("source certificate tag malformed")?;
    let headers: Vec<_> = headers.lines().collect();
    let expected_message = format!(
        "certificate_binary_sha256={}\nsource_build_manifest_sha256={}\n",
        claim.certificate_sha256, claim.manifest_sha256
    );
    if headers.len() != 4
        || headers[0] != format!("object {}", claim.commit)
        || headers[1] != "type commit"
    {
        return Err("source certificate tag does not bind this H and manifest".to_string());
    }
    if headers[2] != format!("tag {TAG}")
        || !headers[3].starts_with("tagger ")
        || message != expected_message
    {
        return Err("source certificate tag does not bind this H and manifest".to_string());
    }
    Ok(())
}

struct SourceClaim<'a> {
    commit: &'a str,
    tree: &'a str,
    manifest_sha256: &'a str,
    certificate_sha256: &'a str,
}

fn authenticated_build(
    root: &std::path::Path,
    claim: &SourceClaim<'_>,
) -> Result<BuildInventory, String> {
    let bytes = owner_private_bytes(&root.join("target/summary-zoom-d-build-manifest.json"))?;
    if format!("{:x}", sha2::Sha256::digest(&bytes)) != claim.manifest_sha256 {
        return Err("tag-bound build manifest digest differs".to_string());
    }
    let manifest: BuildInventory =
        serde_json::from_slice(&bytes).map_err(|_| "source build manifest malformed")?;
    if manifest.schema != "neural-stream.summary-zoom-build-manifest.v1"
        || manifest.source_root != crate::summary_zoom::synthetic::SOURCE_GATE
    {
        return Err("tag-bound build manifest source identity changed".to_string());
    }
    if manifest.source_commit != claim.commit || manifest.source_tree_oid != claim.tree {
        return Err("tag-bound build manifest source identity changed".to_string());
    }
    if manifest.binaries.len() != BINARIES.len()
        || manifest.python_blobs.len() != SCRIPTS.len()
        || manifest
            .binaries
            .get("summary-zoom-source-certificate")
            .is_none_or(|record| record.sha256 != claim.certificate_sha256)
    {
        return Err("tag-bound build manifest source identity changed".to_string());
    }
    Ok(manifest)
}

/// Recheck the clock's exact tag-bound manifest and executable pathname.
/// Invoked at issuance/verification and FINAL sealing, never per arm/request.
pub(crate) fn verified_build_claim(
    checkout: &std::path::Path,
    clock: &serde_json::Value,
) -> Result<std::path::PathBuf, String> {
    let root = std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE);
    if checkout != root
        || checkout
            .canonicalize()
            .map_err(|_| "exact-H source gate unavailable")?
            .as_path()
            != root
    {
        return Err("source build is not rooted in exact-H gate".to_string());
    }
    let commit = git_text(root, &["rev-parse", "--verify", "HEAD"])?;
    let tree = git_text(root, &["rev-parse", "--verify", "HEAD^{tree}"])?;
    if !lower_hex(&commit, 40) || !lower_hex(&tree, 40) {
        return Err("source clock does not bind exact-H gate".to_string());
    }
    if field(clock, "source_commit")? != commit || field(clock, "source_tree_oid")? != tree {
        return Err("source clock does not bind exact-H gate".to_string());
    }
    let manifest_sha256 = field(clock, "source_build_manifest_sha256")?;
    let certificate_sha256 = field(clock, "source_certificate_binary_sha256")?;
    let tag_oid = field(clock, "source_certificate_tag_oid")?;
    let certificate = root.join("target/cargo/debug/summary-zoom-source-certificate");
    if field(clock, "source_certificate_cli")?
        != certificate
            .to_str()
            .ok_or("source certificate path malformed")?
    {
        return Err("source certificate CLI path differs from exact-H build".to_string());
    }
    let claim = SourceClaim {
        commit: &commit,
        tree: &tree,
        manifest_sha256,
        certificate_sha256,
    };
    verified_tag(root, tag_oid, &claim)?;
    let manifest = authenticated_build(root, &claim)?;
    for name in BINARIES {
        physical::verified_binary(
            root,
            name,
            manifest
                .binaries
                .get(name)
                .ok_or("tag-bound build manifest CLI roster changed")?,
        )?;
    }
    for name in SCRIPTS {
        physical::verified_script(
            root,
            name,
            manifest
                .python_blobs
                .get(name)
                .ok_or("tag-bound build manifest script roster changed")?,
        )?;
    }
    Ok(certificate)
}
