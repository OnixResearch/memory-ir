use super::*;

pub(super) fn verified_call(
    receipt: &serde_json::Value,
    call: CallIdentity<'_, '_>,
) -> Result<(Vec<u8>, bool), String> {
    let response = hex_decode(
        receipt["response_hex"]
            .as_str()
            .ok_or("model response missing")?,
    )?;
    let prompt = hex_decode(
        receipt["prompt_hex"]
            .as_str()
            .ok_or("model prompt missing")?,
    )?;
    super::bindings::verify_sources(receipt, &call)?;
    verify_call_identity(receipt, &call)?;
    verify_call_time(receipt, call.window)?;
    let is_length = verify_reason_and_cap(
        receipt,
        &call,
        &response,
        super::super::super::prompt::classify_frame(&prompt),
    )?;
    verify_digest_field(receipt, "response_sha256", &response)?;
    verify_digest_field(receipt, "prompt_sha256", &prompt)?;
    verify_model_identity(receipt)?;
    Ok((response, is_length))
}

/// The runner's listener and clock rules, inside the partition's observed
/// window: a call starts after the run opened, and its audit is written
/// no later than the run's completion.
fn verify_call_time(
    receipt: &serde_json::Value,
    window: super::super::guards::CampaignWindow,
) -> Result<(), String> {
    let pid = receipt["listener_pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());
    let port = receipt["listener_port"]
        .as_u64()
        .and_then(|port| u16::try_from(port).ok());
    let has_listener =
        pid.is_some_and(|pid| pid > 0) && port.is_some_and(|port| port > 0 && port != 11434);
    let wall = |key: &str| receipt[key].as_u64().map(u128::from);
    let has_time = match (
        wall("call_started_wall_unix_ns"),
        wall("call_completed_wall_unix_ns"),
        wall("observed_wall_unix_ns"),
    ) {
        (Some(started), Some(completed), Some(observed)) => {
            started > window.started_wall_unix_ns
                && started <= completed
                && completed <= observed
                && observed <= window.completed_wall_unix_ns
        }
        _ => false,
    };
    if !has_listener || !has_time {
        return Err("model call listener or chronology changed".to_string());
    }
    Ok(())
}

fn verify_reason_and_cap(
    receipt: &serde_json::Value,
    call: &CallIdentity<'_, '_>,
    response: &[u8],
    frame: Option<super::super::super::prompt::CallFrame>,
) -> Result<bool, String> {
    let error = || "model completion or registered output cap changed".to_string();
    let cap = receipt["requested_output_tokens"]
        .as_u64()
        .ok_or_else(error)?;
    let is_registered_cap = if call.arm == "hierarchical_read" {
        match frame {
            Some(super::super::super::prompt::CallFrame::Answer) => cap == 128 && call.is_last,
            Some(super::super::super::prompt::CallFrame::Summary) => {
                cap == 96 && (!call.is_last || !call.is_answered)
            }
            None => false,
        }
    } else {
        // A matched baseline makes one answer call and never retries it.
        cap == 128 && call.is_last
    };
    if !is_registered_cap {
        return Err(error());
    }
    if receipt["output_tokens"]
        .as_u64()
        .is_none_or(|count| count > cap)
    {
        return Err(error());
    }
    let reason = receipt["completion"].as_str().ok_or_else(error)?;
    if reason == "stop" {
        if response.is_empty() || !receipt["http_body_sha256"].is_null() {
            return Err(error());
        }
        // The runner reports an arm unavailable only before its answer call
        // or after a counted length stop, never over a completed answer.
        let is_answer_call = call.arm != "hierarchical_read"
            || matches!(frame, Some(super::super::super::prompt::CallFrame::Answer));
        if is_answer_call && !call.is_answered {
            return Err("unavailable arm completed an answer call".to_string());
        }
        return Ok(false);
    }
    if reason != "length" {
        return Err(error());
    }
    let has_complete_length_evidence = call.is_last
        && response.is_empty()
        && receipt["prompt_tokens"]
            .as_u64()
            .is_some_and(|count| count > 0)
        && receipt["output_tokens"]
            .as_u64()
            .is_some_and(|count| count > 0)
        && receipt["total_duration_ns"]
            .as_u64()
            .is_some_and(|duration| duration > 0)
        && receipt["http_body_sha256"]
            .as_str()
            .is_some_and(super::super::is_present_sha256);
    if !has_complete_length_evidence {
        return Err(error());
    }
    Ok(true)
}
