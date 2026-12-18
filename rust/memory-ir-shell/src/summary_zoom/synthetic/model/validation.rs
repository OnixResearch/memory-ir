use super::*;

pub(super) fn valid_inference(
    input: &[u8],
    revision: ContentIdentity,
    decoding: Decoding,
    max_bytes: u32,
) -> bool {
    if revision != REVISION {
        return false;
    }
    if !valid_prompt_text(input) {
        return false;
    }
    if !valid_byte_budget(max_bytes) {
        return false;
    }
    valid_decoding(decoding)
}

const fn valid_decoding(decoding: Decoding) -> bool {
    if !matches!(decoding.seed, 11 | 23) {
        return false;
    }
    if !matches!(decoding.max_output_tokens, 96 | 128) {
        return false;
    }
    if decoding.temperature_ppm != 700_000 {
        return false;
    }
    if decoding.top_p_ppm != 800_000 {
        return false;
    }
    decoding.top_k == 20
}

const fn valid_prompt_text(input: &[u8]) -> bool {
    if input.is_empty() {
        return false;
    }
    if input.len() > MAX_BYTES {
        return false;
    }
    if std::str::from_utf8(input).is_err() {
        return false;
    }
    true
}

fn valid_byte_budget(max_bytes: u32) -> bool {
    let Ok(limit_bytes) = usize::try_from(max_bytes) else {
        return false;
    };
    if limit_bytes == 0 {
        return false;
    }
    if limit_bytes > MAX_BYTES {
        return false;
    }
    true
}

pub(super) fn committed_sidecar_sha256(
    checkout: &std::path::Path,
    path: &std::path::Path,
) -> Result<String, Error> {
    use sha2::Digest;
    use std::os::unix::fs::MetadataExt;

    let metadata = std::fs::symlink_metadata(path).map_err(|_| Error::Binding)?;
    if !metadata.file_type().is_file() || metadata.uid() != rustix::process::geteuid().as_raw() {
        return Err(Error::Binding);
    }
    if metadata.len() == 0 || metadata.len() > 262_144 {
        return Err(Error::Binding);
    }
    let committed = super::super::git::command(checkout)
        .args(["cat-file", "blob", "HEAD:tools/summary_zoom_ollama_v3.py"])
        .output()
        .map_err(|_| Error::Binding)?;
    if !committed.status.success() || committed.stdout.len() as u64 != metadata.len() {
        return Err(Error::Binding);
    }
    Ok(format!("{:x}", sha2::Sha256::digest(&committed.stdout)))
}
