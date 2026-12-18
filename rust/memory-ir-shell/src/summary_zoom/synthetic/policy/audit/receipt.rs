//! Ordered restricted call evidence; duplicate field names cannot overwrite observations.

pub(super) fn call_value(
    identity: &super::CallIdentity<'_>,
    evidence: &super::CallEvidence<'_>,
    wall_unix_ns: u128,
) -> Result<serde_json::Value, std::io::Error> {
    let mut fields = serde_json::Map::new();
    append_identity(&mut fields, identity, evidence, wall_unix_ns)?;
    append_content(&mut fields, evidence)?;
    append_model(&mut fields, evidence.observed)?;
    append_cost(&mut fields, evidence.observed)?;
    Ok(serde_json::Value::Object(fields))
}

fn put(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    key: &'static str,
    value: serde_json::Value,
) -> Result<(), std::io::Error> {
    let serde_json::map::Entry::Vacant(slot) = fields.entry(key.to_owned()) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "duplicate private audit field",
        ));
    };
    slot.insert(value);
    Ok(())
}

fn append_identity(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    identity: &super::CallIdentity<'_>,
    evidence: &super::CallEvidence<'_>,
    wall_unix_ns: u128,
) -> Result<(), std::io::Error> {
    append_call_info(fields, identity)?;
    append_timestamps(fields, evidence, wall_unix_ns)
}

fn append_call_info(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    identity: &super::CallIdentity<'_>,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "schema",
        serde_json::json!("neural-stream.summary-zoom-restricted-model-call.v2"),
    )?;
    put(fields, "case", serde_json::json!(identity.case_id))?;
    put(fields, "seed", serde_json::json!(identity.seed))?;
    put(fields, "arm", serde_json::json!(identity.arm))?;
    put(fields, "call_index", serde_json::json!(identity.index))
}

fn append_timestamps(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    evidence: &super::CallEvidence<'_>,
    wall_unix_ns: u128,
) -> Result<(), std::io::Error> {
    append_local_times(fields, evidence.synthetic_minute, wall_unix_ns)?;
    append_model_clock(fields, evidence.observed)
}

fn append_local_times(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    synthetic_minute: i64,
    wall_unix_ns: u128,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "synthetic_minute",
        serde_json::json!(synthetic_minute),
    )?;
    put(
        fields,
        "observed_wall_unix_ns",
        serde_json::json!(wall_unix_ns),
    )
}

fn append_model_clock(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "call_started_wall_unix_ns",
        serde_json::json!(observed.call_started_wall_unix_ns),
    )?;
    put(
        fields,
        "call_completed_wall_unix_ns",
        serde_json::json!(observed.call_completed_wall_unix_ns),
    )
}

fn append_content(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    evidence: &super::CallEvidence<'_>,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "source_bindings",
        serde_json::Value::Array(bound_sources(evidence.sources)),
    )?;
    append_prompt(fields, evidence.prompt)?;
    append_response(fields, evidence.response)
}

fn append_prompt(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    prompt: &[u8],
) -> Result<(), std::io::Error> {
    put(
        fields,
        "prompt_hex",
        serde_json::Value::String(super::hex(prompt)),
    )?;
    put(
        fields,
        "prompt_sha256",
        serde_json::Value::String(super::sha(prompt)),
    )
}

fn append_response(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    response: &[u8],
) -> Result<(), std::io::Error> {
    put(
        fields,
        "response_hex",
        serde_json::Value::String(super::hex(response)),
    )?;
    put(
        fields,
        "response_sha256",
        serde_json::Value::String(super::sha(response)),
    )
}

fn append_model(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    append_model_identity(fields, observed)?;
    append_listener(fields, observed)
}

fn append_model_identity(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    let completion = match observed.completion {
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Stop => "stop",
        neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length => "length",
    };
    put(fields, "completion", serde_json::json!(completion))?;
    put(
        fields,
        "http_body_sha256",
        serde_json::json!(observed.http_body_sha256.map(|bytes| super::hex(&bytes))),
    )?;
    put(fields, "model", serde_json::json!(observed.model))?;
    put(
        fields,
        "revision_sha256",
        serde_json::Value::String(super::hex(&observed.revision.digest_bytes())),
    )?;
    put(
        fields,
        "executable_sha256",
        serde_json::Value::String(super::hex(&observed.executable_sha256)),
    )?;
    put(
        fields,
        "manifest_sha256",
        serde_json::Value::String(super::hex(&observed.manifest_sha256)),
    )
}

fn append_listener(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "listener_pid",
        serde_json::json!(observed.listener_pid),
    )?;
    put(
        fields,
        "listener_port",
        serde_json::json!(observed.listener_port),
    )
}

fn append_cost(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    append_tokens(fields, observed)?;
    append_durations(fields, observed)
}

fn append_tokens(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "prompt_tokens",
        serde_json::json!(observed.prompt_tokens),
    )?;
    put(
        fields,
        "output_tokens",
        serde_json::json!(observed.output_tokens),
    )?;
    put(
        fields,
        "requested_output_tokens",
        serde_json::json!(observed.requested_output_tokens),
    )?;
    put(
        fields,
        "cached_prompt_tokens",
        serde_json::json!(observed.cached_prompt_tokens),
    )
}

fn append_durations(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    append_request_durations(fields, observed)?;
    append_evaluation_durations(fields, observed)
}

fn append_request_durations(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "total_duration_ns",
        serde_json::json!(observed.total_duration_ns),
    )?;
    put(
        fields,
        "load_duration_ns",
        serde_json::json!(observed.load_duration_ns),
    )
}

fn append_evaluation_durations(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    observed: &super::super::model::Observation,
) -> Result<(), std::io::Error> {
    put(
        fields,
        "prompt_duration_ns",
        serde_json::json!(observed.prompt_duration_ns),
    )?;
    put(
        fields,
        "output_duration_ns",
        serde_json::json!(observed.output_duration_ns),
    )?;
    put(fields, "attempts", serde_json::json!(observed.attempts))
}

fn bound_sources(sources: &[&super::super::cases::Source]) -> Vec<serde_json::Value> {
    let mut bindings = Vec::with_capacity(sources.len());
    for source in sources {
        bindings.push(serde_json::json!({
            "id": source.id, "slot": source.slot,
            "blake3": blake3::hash(&source.bytes).to_hex().to_string(),
            "bytes_hex": super::hex(&source.bytes),
            "recorded_minute": source.recorded_minute,
            "valid_minute": source.valid_minute,
        }));
    }
    bindings
}
