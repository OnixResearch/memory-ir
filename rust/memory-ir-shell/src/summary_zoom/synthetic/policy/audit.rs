//! Private exact prompt, source and response evidence; never a public result.

use std::io::Write;

use sha2::Digest;

#[path = "audit/private.rs"]
mod private;
#[path = "audit/receipt.rs"]
mod receipt;

/// Publish an immutable restricted receipt only through the caller's private
/// directory descriptor, then verify the inode and exact bytes on readback.
pub(super) fn write_private(
    directory: &std::fs::File,
    name: &str,
    bytes: &[u8],
) -> Result<(), std::io::Error> {
    if !private::valid_name(name) || bytes.len() > 1_048_576 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "private audit bounds",
        ));
    }
    private::require_directory(directory)?;
    let mut file = private::create_file(directory, name)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    directory.sync_all()?;
    private::read_back(directory, name, bytes, &file)
}

pub(super) struct CallIdentity<'a> {
    pub case_id: &'a str,
    pub seed: u64,
    pub arm: &'a str,
    pub index: u8,
}

pub(super) struct CallEvidence<'a> {
    pub sources: &'a [&'a super::cases::Source],
    pub synthetic_minute: i64,
    pub prompt: &'a [u8],
    pub response: &'a [u8],
    pub observed: &'a super::model::Observation,
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for &byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    text
}

fn sha(bytes: &[u8]) -> String {
    hex(&sha2::Sha256::digest(bytes))
}

/// One restricted immutable audit entry. The caller's private synthetic root
/// already has exclusive 0700 ownership; names are generated locally, never
/// taken from a model, source prose or a network response.
pub(super) fn record_call(
    directory: &std::fs::File,
    identity: CallIdentity<'_>,
    evidence: CallEvidence<'_>,
) -> Result<serde_json::Value, std::io::Error> {
    validate_call(&identity, &evidence)?;
    let wall_unix_ns = super::clock::wall_unix_ns().map_err(std::io::Error::other)?;
    if wall_unix_ns < u128::from(evidence.observed.call_completed_wall_unix_ns) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "model call audit predates its observed response",
        ));
    }
    let value = receipt::call_value(&identity, &evidence, wall_unix_ns)?;
    persist_call(directory, &identity, &value)?;
    Ok(value)
}

fn persist_call(
    directory: &std::fs::File,
    identity: &CallIdentity<'_>,
    value: &serde_json::Value,
) -> Result<(), std::io::Error> {
    let file_name = entry_name("arm", identity);
    write_private(
        directory,
        &file_name,
        &serde_json::to_vec(value).map_err(std::io::Error::other)?,
    )
}

fn entry_name(prefix: &str, identity: &CallIdentity<'_>) -> String {
    format!(
        "{}-{}-{}-{}-{}.json",
        prefix,
        identity.case_id.replace('/', "-"),
        identity.seed,
        identity.arm,
        identity.index
    )
}

fn validate_call(
    identity: &CallIdentity<'_>,
    evidence: &CallEvidence<'_>,
) -> Result<(), std::io::Error> {
    if !valid_identity(identity) {
        return Err(unbound_receipt());
    }
    validate_receipt_times(evidence)?;
    if evidence.observed.prompt_sha256.as_slice()
        != sha2::Sha256::digest(evidence.prompt).as_slice()
    {
        return Err(unbound_receipt());
    }
    if evidence.observed.response_sha256.as_slice()
        != sha2::Sha256::digest(evidence.response).as_slice()
    {
        return Err(unbound_receipt());
    }
    if !matches!(evidence.observed.requested_output_tokens, 96 | 128)
        || evidence.observed.output_tokens > u64::from(evidence.observed.requested_output_tokens)
    {
        return Err(unbound_receipt());
    }
    let is_valid_completion = match evidence.observed.completion {
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Stop => {
            !evidence.response.is_empty() && evidence.observed.http_body_sha256.is_none()
        }
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length => {
            evidence.response.is_empty()
                && evidence
                    .observed
                    .http_body_sha256
                    .is_some_and(|digest| digest != [0; 32])
                && evidence.observed.prompt_tokens > 0
                && evidence.observed.output_tokens > 0
                && evidence.observed.total_duration_ns > 0
        }
    };
    if !is_valid_completion {
        return Err(unbound_receipt());
    }
    Ok(())
}

fn validate_receipt_times(evidence: &CallEvidence<'_>) -> Result<(), std::io::Error> {
    if evidence.observed.call_started_wall_unix_ns > evidence.observed.call_completed_wall_unix_ns {
        return Err(unbound_receipt());
    }
    for source in evidence.sources {
        let is_source_current = (0..120).contains(&source.recorded_minute)
            && source.recorded_minute <= evidence.synthetic_minute
            && (0..120).contains(&source.valid_minute)
            && source.valid_minute <= evidence.synthetic_minute;
        if !is_source_current {
            return Err(unbound_receipt());
        }
    }
    Ok(())
}

fn unbound_receipt() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "unbound model receipt")
}

fn valid_identity(identity: &CallIdentity<'_>) -> bool {
    matches!(
        identity.arm,
        "memory_off" | "raw_source" | "hierarchical_read"
    ) && matches!(identity.seed, 11 | 23)
        && matches!(identity.index, 0..=8)
        && identity
            .case_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'/'))
}

/// Preserve an attempted request even when a complete model observation never
/// existed; its tokens are UNKNOWN, not zero or a discounted successful call.
pub(super) fn record_failed_attempt(
    directory: &std::fs::File,
    identity: CallIdentity<'_>,
    input: &[u8],
    sidecar_line: Option<&[u8]>,
) -> Result<(), std::io::Error> {
    if !valid_identity(&identity) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unbound failed attempt",
        ));
    }
    let entry = failed_entry(&identity, input, sidecar_line);
    let file_name = entry_name("failed", &identity);
    write_private(
        directory,
        &file_name,
        &serde_json::to_vec(&entry).map_err(std::io::Error::other)?,
    )
}

fn failed_entry(
    identity: &CallIdentity<'_>,
    input: &[u8],
    sidecar_line: Option<&[u8]>,
) -> serde_json::Value {
    let CallIdentity {
        case_id,
        seed,
        arm,
        index,
    } = *identity;
    serde_json::json!({
        "schema": "neural-stream.summary-zoom-failed-model-attempt.v2",
        "case": case_id, "seed": seed, "arm": arm, "call_index": index,
        "prompt_hex": hex(input), "prompt_sha256": sha(input),
        "sidecar_error_hex": sidecar_line.map(hex),
        "observed_tokens": null,
        "evidence_invalid": true,
    })
}
