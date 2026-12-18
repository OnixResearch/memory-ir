use super::*;

/// Preserve the numeric v1 receipt wire while distinguishing a TCP port from a quantity.
#[derive(serde::Deserialize)]
#[serde(transparent)]
struct ObservedListenerPort(u16);

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct OpaqueCall<'a> {
    schema: String,
    case: String,
    seed: u64,
    arm: String,
    call_index: u64,
    #[serde(rename = "source_bindings")]
    _source_bindings: serde::de::IgnoredAny,
    #[serde(borrow)]
    prompt_hex: &'a str,
    #[serde(rename = "response_hex")]
    _response_hex: serde::de::IgnoredAny,
    completion: String,
    http_body_sha256: Option<String>,
    prompt_sha256: String,
    response_sha256: String,
    model: String,
    revision_sha256: String,
    executable_sha256: String,
    manifest_sha256: String,
    #[serde(rename = "synthetic_minute")]
    _synthetic_minute: i64,
    observed_wall_unix_ns: u128,
    call_started_wall_unix_ns: u64,
    call_completed_wall_unix_ns: u64,
    listener_pid: u32,
    listener_port: ObservedListenerPort,
    prompt_tokens: u64,
    output_tokens: u64,
    requested_output_tokens: u64,
    cached_prompt_tokens: u64,
    total_duration_ns: u64,
    #[serde(rename = "load_duration_ns")]
    _load_duration_ns: u64,
    #[serde(rename = "prompt_duration_ns")]
    _prompt_duration_ns: u64,
    #[serde(rename = "output_duration_ns")]
    _output_duration_ns: u64,
    attempts: u8,
}

/// Bind exact private receipt bytes and the observable call envelope only.
/// The independent post-release reviewer, not this sealer, verifies content
/// digests against output bytes and reconstructs answers or oracle labels.
pub(super) fn checked_opaque_call(
    bytes: &[u8],
    location: OpaqueLocation<'_>,
) -> Result<OpaqueCosts, String> {
    let call: OpaqueCall<'_> =
        serde_json::from_slice(bytes).map_err(|_| "FINAL opaque model-call envelope malformed")?;
    let is_identity = call.schema == "neural-stream.summary-zoom-restricted-model-call.v2"
        && call.case == location.case
        && call.seed == location.seed
        && call.arm == location.arm
        && Some(call.call_index) == u64::try_from(location.call_index).ok()
        && call.attempts == 1;
    let is_model = call.model == crate::summary_zoom::synthetic::model::MODEL
        && call.revision_sha256 == crate::summary_zoom::synthetic::model::REVISION_HEX
        && call.executable_sha256 == crate::summary_zoom::synthetic::model::EXECUTABLE_HEX
        && call.manifest_sha256 == crate::summary_zoom::synthetic::model::MANIFEST_HEX;
    let has_digests = is_sha256(&call.prompt_sha256) && is_sha256(&call.response_sha256);
    let has_completion = call.output_tokens <= call.requested_output_tokens
        && match call.completion.as_str() {
            "stop" => call.http_body_sha256.is_none() && call.response_sha256 != digest(b""),
            "length" => {
                location.is_last
                    && call.prompt_tokens > 0
                    && call.output_tokens > 0
                    && call.total_duration_ns > 0
                    && call.response_sha256 == digest(b"")
                    && call
                        .http_body_sha256
                        .as_deref()
                        .is_some_and(is_present_sha256)
            }
            _ => false,
        }
        && super::readback::registered_cap(
            location.arm,
            crate::summary_zoom::synthetic::prompt::classify_hex_frame(call.prompt_hex),
            call.requested_output_tokens,
            location.is_last,
        );
    let has_time = call.listener_pid > 0
        && call.listener_port.0 > 0
        && call.listener_port.0 != 11434
        && call.call_started_wall_unix_ns > 0
        && u128::from(call.call_started_wall_unix_ns) > location.window.started_wall_unix_ns
        && call.call_started_wall_unix_ns <= call.call_completed_wall_unix_ns
        && u128::from(call.call_completed_wall_unix_ns) <= call.observed_wall_unix_ns
        && call.observed_wall_unix_ns <= location.window.completed_wall_unix_ns;
    let has_call_identity = is_identity && is_model;
    let has_observation = has_digests && has_time && has_completion;
    if !has_call_identity || !has_observation {
        return Err(
            "FINAL model-call identity, digest envelope, or chronology changed".to_string(),
        );
    }
    Ok(OpaqueCosts {
        prompt_tokens: call.prompt_tokens,
        output_tokens: call.output_tokens,
        cached_prompt_tokens: call.cached_prompt_tokens,
        budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new(),
    })
}

pub(super) fn checked_opaque_row(
    row: &super::super::collection::OpaqueRow,
    costs: OpaqueCosts,
) -> Result<(u64, u64), String> {
    let has_resources = row.model_calls <= 8
        && row.model_call_receipts == row.model_calls
        && row.wall_ns <= MAX_ARM_WALL_NS
        && row.peak_process_rss_bytes <= 8_u64.saturating_mul(1024_u64.pow(3));
    let has_stages = row.candidate_generation_wall_ns <= row.wall_ns
        && row.zoom_wall_ns <= row.wall_ns
        && row.admission_receipt_wall_ns <= row.wall_ns
        && row
            .candidate_generation_wall_ns
            .checked_add(row.zoom_wall_ns)
            .is_some_and(|total| total <= row.wall_ns)
        && (row.observed_admission_receipts == 0) == (row.admission_receipt_wall_ns == 0);
    if !has_resources || !has_stages {
        return Err("FINAL arm resource or stage timing changed".to_string());
    }
    if row.prompt_tokens != costs.prompt_tokens
        || row.output_tokens != costs.output_tokens
        || row.cached_prompt_tokens != costs.cached_prompt_tokens
    {
        return Err("FINAL row and opaque call costs disagree".to_string());
    }
    let charged_tokens = costs
        .prompt_tokens
        .checked_add(costs.output_tokens)
        .ok_or("FINAL charged token total overflow")?;
    Ok((charged_tokens, row.wall_ns))
}
