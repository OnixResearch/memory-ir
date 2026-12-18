use super::*;

type BindingCheck = Result<(), String>;

pub(super) fn verify_sources(
    receipt: &serde_json::Value,
    call: &CallIdentity<'_, '_>,
) -> BindingCheck {
    let bindings = receipt["source_bindings"]
        .as_array()
        .ok_or("source bindings missing")?;
    if call.arm == "memory_off" {
        return if bindings.is_empty() {
            Ok(())
        } else {
            Err("model call is not bound to authorized exact source bytes".to_string())
        };
    }
    verify_order(bindings, call)?;
    for binding in bindings {
        verify_binding(binding, call.eligible)?;
    }
    Ok(())
}

fn verify_order(bindings: &[serde_json::Value], call: &CallIdentity<'_, '_>) -> BindingCheck {
    if !call.is_answered {
        return Ok(());
    }
    if !call.is_last {
        return Ok(());
    }
    if bindings.len() != call.eligible.len() {
        return Err("model call is not bound to authorized exact source bytes".to_string());
    }
    let error = "answer call omitted or reordered authorized source";
    for (slot, binding) in bindings.iter().enumerate() {
        let id = binding["id"].as_str().ok_or(error)?;
        if id != call.eligible[slot].id {
            return Err(error.to_string());
        }
    }
    Ok(())
}

fn verify_binding(
    binding: &serde_json::Value,
    eligible: &[&super::super::super::cases::Source],
) -> BindingCheck {
    let error = "model call is not bound to authorized exact source bytes";
    let id = binding["id"].as_str().ok_or(error)?;
    let source = eligible
        .iter()
        .find(|source| source.id == id)
        .ok_or(error)?;
    verify_binding_coordinates(binding, source)?;
    verify_binding_bytes(binding, source)
}

fn verify_binding_coordinates(
    binding: &serde_json::Value,
    source: &super::super::super::cases::Source,
) -> BindingCheck {
    let error = "model call is not bound to authorized exact source bytes";
    let slot = binding["slot"].as_u64().ok_or(error)?;
    if slot != u64::from(source.slot) {
        return Err(error.to_string());
    }
    let recorded_minute = binding["recorded_minute"].as_i64().ok_or(error)?;
    if recorded_minute != source.recorded_minute {
        return Err(error.to_string());
    }
    let valid_minute = binding["valid_minute"].as_i64().ok_or(error)?;
    if valid_minute != source.valid_minute {
        return Err(error.to_string());
    }
    Ok(())
}

fn verify_binding_bytes(
    binding: &serde_json::Value,
    source: &super::super::super::cases::Source,
) -> BindingCheck {
    let error = "model call is not bound to authorized exact source bytes";
    let hash = binding["blake3"].as_str().ok_or(error)?;
    if hash != blake3::hash(&source.bytes).to_hex().as_str() {
        return Err(error.to_string());
    }
    let bytes_hex = binding["bytes_hex"].as_str().ok_or(error)?;
    if !encoded_matches(bytes_hex, &source.bytes) {
        return Err(error.to_string());
    }
    Ok(())
}
