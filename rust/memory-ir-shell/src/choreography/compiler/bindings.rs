const EFFECT_FAMILY: &[u8] = b"neural-stream.memory-choreography-effects.v1";

pub(super) fn message_identities(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
) -> Result<
    [neural_stream_memory_ir_core::choreography::MessageTypeIdentity; 4],
    crate::choreography::ChoreographyFailure,
> {
    let mut result =
        [neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes([0; 32]); 4];
    for (index, identity) in result.iter_mut().enumerate() {
        let material = format!(
            "neural-stream.memory-choreography.message.v1:{}:{}",
            kind_label(kind),
            index.saturating_add(1)
        );
        *identity = neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes(
            kamacite_identity(
                kamacite_core::IdentityDomain::CanonicalValue,
                material.as_bytes(),
            )?,
        );
    }
    Ok(result)
}

pub(super) fn operation_identity(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
) -> Result<
    neural_stream_memory_ir_core::choreography::OperationIdentity,
    crate::choreography::ChoreographyFailure,
> {
    let descriptor = kamacite_core::SemanticOperationDescriptor {
        schema_version: kamacite_core::SEMANTIC_OPERATION_SCHEMA_VERSION,
        effect_family_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::AlgebraicEffect,
            EFFECT_FAMILY,
        ),
        parameter_schema_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::CanonicalValue,
            format!("{}-effect-plan", kind_label(kind)).as_bytes(),
        ),
        result_schema_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::CanonicalValue,
            format!("{}-effect-observation", kind_label(kind)).as_bytes(),
        ),
        continuation_contract: kamacite_core::ContinuationContract::None,
        replay_class: kamacite_core::ReplayClass::Recorded,
        dependency_identities: vec![
            kamacite_core::compute_identity(
                kamacite_core::IdentityDomain::Source,
                super::CHOREGRAPH_REVISION.as_bytes(),
            ),
            kamacite_core::compute_identity(
                kamacite_core::IdentityDomain::Source,
                super::model::ANIMUS_REVISION.as_bytes(),
            ),
        ],
        implementation: kamacite_core::OperationImplementation::DefaultBehavior(
            kamacite_core::compute_identity(
                kamacite_core::IdentityDomain::CanonicalValue,
                format!("neural-stream.{}.v1", kind_label(kind)).as_bytes(),
            ),
        ),
    };
    debug_assert_eq!(descriptor.dependency_identities.len(), 2);
    debug_assert_eq!(
        descriptor.replay_class,
        kamacite_core::ReplayClass::Recorded
    );
    let identified = kamacite_core::identify_semantic_operation(&descriptor)
        .map_err(|_error| crate::choreography::ChoreographyFailure::Identity)?;
    Ok(
        neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes(parse_hex(
            identified.identity.to_wire().hex.as_str(),
        )?),
    )
}

pub(super) fn protocol_identity(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
    messages: [neural_stream_memory_ir_core::choreography::MessageTypeIdentity; 4],
    operation: neural_stream_memory_ir_core::choreography::OperationIdentity,
) -> neural_stream_memory_ir_core::choreography::ProtocolIdentity {
    let mut hasher = blake3::Hasher::new_derive_key("neural-stream critical protocol v1");
    hasher.update(kind_label(kind).as_bytes());
    hasher.update(&super::model::PROTOCOL_VERSION.to_le_bytes());
    for message in messages {
        hasher.update(&message.bytes());
    }
    hasher.update(&operation.bytes());
    neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes(
        *hasher.finalize().as_bytes(),
    )
}

pub(super) fn placeholder_projection(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
) -> neural_stream_memory_ir_core::choreography::ProjectionIdentity {
    neural_stream_memory_ir_core::choreography::ProjectionIdentity::from_bytes(
        *blake3::hash(kind_label(kind).as_bytes()).as_bytes(),
    )
}

pub(super) fn source_envelope(
    protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity,
    evaluated: &[u8],
) -> Vec<u8> {
    let capacity_bytes = protocol.bytes().len().saturating_add(evaluated.len());
    let mut envelope = Vec::with_capacity(capacity_bytes);
    envelope.extend_from_slice(&protocol.bytes());
    envelope.extend_from_slice(evaluated);
    debug_assert_eq!(envelope.len(), capacity_bytes);
    debug_assert!(envelope.capacity() >= envelope.len());
    envelope
}

pub(super) fn parse_hex(value: &str) -> Result<[u8; 32], crate::choreography::ChoreographyFailure> {
    if value.len() != 64 || !value.is_ascii() {
        return Err(crate::choreography::ChoreographyFailure::Identity);
    }
    let mut bytes = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = core::str::from_utf8(chunk)
            .map_err(|_error| crate::choreography::ChoreographyFailure::Identity)?;
        bytes[index] = u8::from_str_radix(text, 16)
            .map_err(|_error| crate::choreography::ChoreographyFailure::Identity)?;
    }
    Ok(bytes)
}

pub(super) fn message_hex(
    identity: neural_stream_memory_ir_core::choreography::MessageTypeIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.bytes())
        .to_hex()
        .to_string()
}

pub(super) fn operation_hex(
    identity: neural_stream_memory_ir_core::choreography::OperationIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.bytes())
        .to_hex()
        .to_string()
}

pub(super) const fn kind_label(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
) -> &'static str {
    match kind {
        neural_stream_memory_ir_core::choreography::CriticalProtocol::MemoryPublication => {
            "memory-publication"
        }
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect => "tool-effect",
        neural_stream_memory_ir_core::choreography::CriticalProtocol::CandidatePromotion => {
            "candidate-promotion"
        }
        neural_stream_memory_ir_core::choreography::CriticalProtocol::EvidenceInvalidation => {
            "evidence-invalidation"
        }
    }
}

fn kamacite_identity(
    domain: kamacite_core::IdentityDomain,
    material: &[u8],
) -> Result<[u8; 32], crate::choreography::ChoreographyFailure> {
    let identity = kamacite_core::compute_identity(domain, material);
    parse_hex(identity.hex.as_str())
}

#[cfg(test)]
mod tests {
    use super::{kind_label, parse_hex};
    use neural_stream_memory_ir_core::choreography::CriticalProtocol as K;

    // Identity hex must have exactly 64 ASCII bytes.
    #[test]
    fn parse_hex_rejects_both_wrong_lengths() {
        assert_eq!(
            parse_hex(&"a".repeat(63)),
            Err(crate::choreography::ChoreographyFailure::Identity)
        );
        assert_eq!(
            parse_hex(&"a".repeat(65)),
            Err(crate::choreography::ChoreographyFailure::Identity)
        );
    }

    // Non-ASCII text cannot be accepted as a 32-byte hexadecimal identity.
    #[test]
    fn parse_hex_rejects_non_ascii_at_valid_byte_length() {
        let input = format!("{}é", "0".repeat(62));
        assert_eq!(input.len(), 64);
        assert_eq!(
            parse_hex(&input),
            Err(crate::choreography::ChoreographyFailure::Identity)
        );
    }

    // Valid hex decodes to exactly 32 identity bytes.
    #[test]
    fn parse_hex_decodes_exact_32_byte_value() {
        assert_eq!(parse_hex(&"01".repeat(32)), Ok([1; 32]));
    }

    // Critical protocol labels remain stable and distinct.
    #[test]
    fn protocol_kind_labels_are_stable_and_distinct() {
        assert_eq!(
            [
                K::MemoryPublication,
                K::ToolEffect,
                K::CandidatePromotion,
                K::EvidenceInvalidation
            ]
            .map(kind_label),
            [
                "memory-publication",
                "tool-effect",
                "candidate-promotion",
                "evidence-invalidation"
            ]
        );
    }
}
