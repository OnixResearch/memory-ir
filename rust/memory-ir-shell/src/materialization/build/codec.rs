pub(super) struct Decoded {
    pub request: mantle_build_contract::BuildRequest,
    pub observation: mantle_build_contract::BuildObservation,
    pub binding: neural_stream_memory_ir_core::materialization::build::RecordBinding,
}

pub(super) fn decode(
    input: super::Input<'_>,
    scope: neural_stream_memory_ir_core::materialization::build::Scope,
) -> Result<Decoded, super::Error> {
    if input.request.is_empty() || input.request.len() > super::REQUEST_LIMIT_BYTES {
        return Err(super::Error::RecordLimit);
    }
    if input.observation.is_empty() || input.observation.len() > super::OBSERVATION_LIMIT_BYTES {
        return Err(super::Error::RecordLimit);
    }
    let request: mantle_build_contract::BuildRequest =
        serde_json::from_slice(input.request).map_err(|_error| super::Error::Wire)?;
    let observation: mantle_build_contract::BuildObservation =
        serde_json::from_slice(input.observation).map_err(|_error| super::Error::Wire)?;
    let builder = mantle_build_contract::Identity::new(format!(
        "{}{}",
        mantle_build_contract::BLAKE3_PREFIX,
        blake3::Hash::from_bytes(scope.builder.digest_bytes()).to_hex()
    ))
    .map_err(|_error| super::Error::Wire)?;
    mantle_build_contract::validate_observation(&request, &builder, &observation)
        .map_err(super::Error::Owner)?;
    // Label translation is not native identity, output meaning, or authentication.
    for label in &request.required_products {
        super::projection::role(label)?;
    }
    // The scope never projects these identities, but each must still name
    // something: the all-zero absent digest is refused like a malformed one.
    let unprojected = [
        &request.idempotency_key,
        &request.effect_identity,
        &request.attempt_identity,
        &request.candidate_identity,
        &request.pipeline_revision_identity,
        &request.plan_identity,
        &request.policy_identity,
    ];
    for value in unprojected.into_iter().chain(&observation.logs) {
        super::projection::identity(value)?;
    }
    let binding = neural_stream_memory_ir_core::materialization::build::RecordBinding {
        training: scope.training,
        invocation: super::projection::identity(&request.identity)?,
        observation: super::projection::identity(&observation.identity)?,
        request_record: digest(input.request),
        observation_record: digest(input.observation),
    };
    debug_assert!(input.request.len() <= super::REQUEST_LIMIT_BYTES);
    debug_assert!(input.observation.len() <= super::OBSERVATION_LIMIT_BYTES);
    Ok(Decoded {
        request,
        observation,
        binding,
    })
}

fn digest(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}
