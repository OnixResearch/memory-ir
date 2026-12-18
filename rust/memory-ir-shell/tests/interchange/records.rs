//! Consume the real owner-emitted Mantle interchange records as a fixed fixture.
//!
//! This admits the published owner emitter's wire output under the adopted
//! consumer contract and ties each product identity to independently hashed
//! product bytes. It is inspection only: no custody, evidence authentication,
//! evaluation, or promotion.

const REQUEST: &[u8] = include_bytes!("../fixtures/mantle-interchange/request.json");
const OBSERVATION: &[u8] = include_bytes!("../fixtures/mantle-interchange/observation.json");
const TENSOR: &[u8] = include_bytes!("../fixtures/mantle-interchange/tensor");
const TRANSCRIPT: &[u8] = include_bytes!("../fixtures/mantle-interchange/transcript");

#[test]
fn real_owner_records_admit_under_the_adopted_contract() -> Result<(), String> {
    let request: mantle_build_contract::BuildRequest =
        serde_json::from_slice(REQUEST).map_err(|error| error.to_string())?;
    let observation: mantle_build_contract::BuildObservation =
        serde_json::from_slice(OBSERVATION).map_err(|error| error.to_string())?;

    assert_eq!(request.schema, "mantle.build-request.v1");
    assert_eq!(observation.schema, "mantle.build-observation.v1");
    assert_eq!(
        mantle_build_contract::request_identity(&request),
        request.identity
    );
    assert_eq!(
        mantle_build_contract::observation_identity(&observation),
        observation.identity
    );
    assert_eq!(observation.request_identity, request.identity);
    mantle_build_contract::validate_observation(
        &request,
        &observation.builder_identity,
        &observation,
    )
    .map_err(|error| format!("{error:?}"))?;

    assert_eq!(observation.products.len(), request.required_products.len());
    let expected = [
        ("tensor", blake3::hash(TENSOR)),
        ("transcript", blake3::hash(TRANSCRIPT)),
    ];
    for (product, (name, digest)) in observation.products.iter().zip(expected) {
        assert_eq!(product.name.as_str(), name);
        assert_eq!(
            product.artifact_identity.as_str(),
            format!("b3:{}", digest.to_hex())
        );
    }
    assert_eq!(TENSOR.len(), 102);
    assert_eq!(TRANSCRIPT.len(), 9184);
    assert_eq!(observation.logs.len(), 1);
    assert!(observation.receipt_identity.is_some());

    // Interpret the real product bytes with the adopted scalar codec. Decoding is
    // not authentication; it binds the declared schema and ordered observations.
    let decoded =
        neural_stream_memory_ir_shell::materialization::scalar::decode(TENSOR, TRANSCRIPT, 200)
            .map_err(|error| format!("{error:?}"))?;
    assert!((decoded.parameters()[0] - 3.2318996073778394).abs() < 1e-12);
    assert!(decoded.parameters()[1].abs() < 1e-15);
    assert_eq!(decoded.trace().observations.len(), 200);
    Ok(())
}
