pub(super) fn observation(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
    messages: [neural_stream_memory_ir_core::choreography::MessageTypeIdentity; 4],
    operation: neural_stream_memory_ir_core::choreography::OperationIdentity,
    bundle: &choregraph_choreography::ProjectionBundle,
) -> Result<super::ProjectionObservation, crate::choreography::ChoreographyFailure> {
    let artifacts = [
        bundle.source(),
        bundle.global(),
        bundle.local_set(),
        bundle.receipt(),
    ];
    let mut canonical_bytes = artifacts.iter().try_fold(0_usize, |total, artifact| {
        total
            .checked_add(artifact.packed_bytes.len())
            .ok_or(crate::choreography::ChoreographyFailure::ProjectionMismatch)
    })?;
    let mut local_identities = Vec::with_capacity(bundle.locals().len());
    for local in bundle.locals() {
        canonical_bytes = canonical_bytes
            .checked_add(local.artifact.packed_bytes.len())
            .ok_or(crate::choreography::ChoreographyFailure::ProjectionMismatch)?;
        local_identities.push(local.artifact.identity.hex.clone());
    }
    let mut message_type_identities = Vec::with_capacity(messages.len());
    for message in messages {
        message_type_identities.push(super::bindings::message_hex(message));
    }
    debug_assert_eq!(local_identities.len(), bundle.locals().len());
    debug_assert_eq!(message_type_identities.len(), messages.len());
    Ok(super::ProjectionObservation {
        protocol: super::bindings::kind_label(kind),
        choregraph_revision: super::CHOREGRAPH_REVISION,
        trellis_revision: super::TRELLIS_REVISION,
        source_identity: bundle.source().identity.hex.clone(),
        global_identity: bundle.global().identity.hex.clone(),
        local_set_identity: bundle.local_set().identity.hex.clone(),
        receipt_identity: bundle.receipt().identity.hex.clone(),
        local_identities,
        message_type_identities,
        protected_operation_identity: super::bindings::operation_hex(operation),
        local_count: bundle.locals().len(),
        canonical_bytes,
        is_canonical_preserves: true,
        has_effect_authority: false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{bindings, input};
    use super::observation;
    use neural_stream_memory_ir_core::choreography::{
        CriticalProtocol, ProtocolBindingDraft, ProtocolContract,
    };

    // Receipt observations count the packed bytes of every canonical artifact.
    #[test]
    fn observation_counts_all_canonical_artifact_bytes_exactly() {
        let kind = CriticalProtocol::MemoryPublication;
        let messages = bindings::message_identities(kind).unwrap();
        let operation = bindings::operation_identity(kind).unwrap();
        let protocol = bindings::protocol_identity(kind, messages, operation);
        let contract = ProtocolContract::new(
            kind,
            1,
            ProtocolBindingDraft {
                protocol,
                projection: bindings::placeholder_projection(kind),
                messages,
                protected_operation: operation,
            },
        )
        .unwrap();
        let source = input::source_for(&contract).unwrap();
        let evaluated = serde_json::to_vec(&source).unwrap();
        let admitted = choregraph_choreography::admit_source(source).unwrap();
        let envelope = bindings::source_envelope(protocol, &evaluated);
        let materials =
            choregraph_choreography::ProjectionMaterials::reviewed(&envelope, &evaluated);
        let bundle =
            choregraph_choreography::build_projection_bundle(&admitted, &materials).unwrap();

        let expected = [
            bundle.source(),
            bundle.global(),
            bundle.local_set(),
            bundle.receipt(),
        ]
        .iter()
        .map(|artifact| artifact.packed_bytes.len())
        .chain(
            bundle
                .locals()
                .iter()
                .map(|local| local.artifact.packed_bytes.len()),
        )
        .sum::<usize>();
        let observed = observation(kind, messages, operation, &bundle).unwrap();
        assert_eq!(observed.canonical_bytes, expected);
        assert_eq!(observed.local_count, bundle.locals().len());
    }
}
