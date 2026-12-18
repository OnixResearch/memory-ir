/// Canonical request bytes, not an observed materialization receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Projection {
    /// Packed Preserves encoding from the pinned Kamacite adapter.
    pub packed: Vec<u8>,
    /// BLAKE3 of the complete packed bytes, not a caller-generated request ID.
    pub binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Bind every input, build field, output schema, service, and limit to bytes.
pub fn project(
    request: &neural_stream_memory_ir_core::materialization::training::Request,
) -> Result<Projection, super::Error> {
    let wire = super::wire::from_request(request);
    let encoded = kamacite_core::encode_typed_preserves(&wire, schema(), limits())
        .map_err(|_error| super::Error::Projection)?;
    verify(request, &encoded.packed_bytes)?;
    let binding = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(&encoded.packed_bytes).as_bytes(),
    );
    Ok(Projection {
        packed: encoded.packed_bytes,
        binding,
    })
}

/// Reject changed, malformed, or nonmatching bytes against the complete request.
///
/// The bytes are compared with the request's canonical encoding before anything
/// parses them, so input that crashes the pinned decoder never reaches it.
pub fn verify(
    request: &neural_stream_memory_ir_core::materialization::training::Request,
    packed: &[u8],
) -> Result<(), super::Error> {
    let expected = super::wire::from_request(request);
    let expected_bytes = kamacite_core::encode_typed_preserves(&expected, schema(), limits())
        .map_err(|_error| super::Error::Projection)?;
    if expected_bytes.packed_bytes != packed {
        return Err(super::Error::Projection);
    }
    kamacite_core::verify_typed_preserves(
        &expected_bytes.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        &expected,
        schema(),
        limits(),
    )
    .map_err(|_error| super::Error::Projection)?;
    debug_assert!(!packed.is_empty());
    debug_assert!(packed.len() <= limits().max_input_bytes);
    Ok(())
}

const fn schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: "neural-stream.parametric-training-request.v2",
        root_label: "parametric-training-request",
    }
}

const fn limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: 1 << 20,
        max_output_bytes: 1 << 20,
        max_depth: 16,
        max_collection_items: 1024,
        max_atom_bytes: 1 << 16,
        max_values: 4096,
    }
}
