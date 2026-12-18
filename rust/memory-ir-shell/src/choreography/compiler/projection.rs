/// Compile one critical protocol through the pinned Choregraph projector.
pub fn compile_protocol(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
) -> Result<super::CompiledProtocol, crate::choreography::ChoreographyFailure> {
    if choregraph_choreography::TRELLIS_REVISION != super::TRELLIS_REVISION {
        return Err(crate::choreography::ChoreographyFailure::SourceCohortMismatch);
    }
    let messages = super::bindings::message_identities(kind)?;
    let operation = super::bindings::operation_identity(kind)?;
    let protocol = super::bindings::protocol_identity(kind, messages, operation);
    let provisional = build_contract(
        kind,
        protocol,
        super::bindings::placeholder_projection(kind),
        messages,
        operation,
    )?;
    let source = super::input::source_for(&provisional)?;
    let evaluated = serde_json::to_vec(&source)
        .map_err(|_error| crate::choreography::ChoreographyFailure::ChoregraphEncoding)?;
    let admitted = choregraph_choreography::admit_source(source)
        .map_err(|_issues| crate::choreography::ChoreographyFailure::ChoregraphProjection)?;
    let projected = choregraph_choreography::project_all(&admitted)
        .map_err(|_issues| crate::choreography::ChoreographyFailure::ChoregraphProjection)?;
    let envelope = super::bindings::source_envelope(protocol, &evaluated);
    let materials = choregraph_choreography::ProjectionMaterials::reviewed(&envelope, &evaluated);
    let bundle = choregraph_choreography::build_projection_bundle(&admitted, &materials)
        .map_err(|_issues| crate::choreography::ChoreographyFailure::ChoregraphProjection)?;
    verify_bundle(&bundle)?;
    let projection = neural_stream_memory_ir_core::choreography::ProjectionIdentity::from_bytes(
        super::bindings::parse_hex(&bundle.local_set().identity.hex)?,
    );
    let contract = build_contract(kind, protocol, projection, messages, operation)?;
    super::input::validate_projected_roles(&contract, &projected)?;
    let mut quotations = Vec::with_capacity(projected.locals.locals.len());
    for local in &projected.locals.locals {
        quotations.push(crate::choreography::map_local_protocol(local)?);
    }
    let observation = super::receipt::observation(kind, messages, operation, &bundle)?;
    debug_assert_eq!(quotations.len(), contract.participants().len());
    debug_assert_eq!(observation.local_count, quotations.len());
    Ok(super::CompiledProtocol {
        contract,
        quotations,
        observation,
    })
}

fn build_contract(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
    protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity,
    projection: neural_stream_memory_ir_core::choreography::ProjectionIdentity,
    messages: [neural_stream_memory_ir_core::choreography::MessageTypeIdentity; 4],
    operation: neural_stream_memory_ir_core::choreography::OperationIdentity,
) -> Result<
    neural_stream_memory_ir_core::choreography::ProtocolContract,
    crate::choreography::ChoreographyFailure,
> {
    Ok(
        neural_stream_memory_ir_core::choreography::ProtocolContract::new(
            kind,
            super::model::PROTOCOL_VERSION,
            neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
                protocol,
                projection,
                messages,
                protected_operation: operation,
            },
        )?,
    )
}

fn verify_bundle(
    bundle: &choregraph_choreography::ProjectionBundle,
) -> Result<(), crate::choreography::ChoreographyFailure> {
    choregraph_choreography::verify_projection_receipt(
        bundle,
        bundle.receipt_body(),
        &bundle.receipt().packed_bytes,
    )
    .map_err(|_issues| crate::choreography::ChoreographyFailure::ChoregraphProjection)
}

#[cfg(test)]
mod tests {
    use super::super::{bindings, input};
    use neural_stream_memory_ir_core::choreography::CriticalProtocol;

    // Projection validation compares the exact role set, independent of order.
    #[test]
    fn projected_role_set_must_match_contract_exactly() {
        let kind = CriticalProtocol::ToolEffect;
        let messages = bindings::message_identities(kind).unwrap();
        let operation = bindings::operation_identity(kind).unwrap();
        let protocol = bindings::protocol_identity(kind, messages, operation);
        let contract = super::build_contract(
            kind,
            protocol,
            bindings::placeholder_projection(kind),
            messages,
            operation,
        )
        .unwrap();
        let source = input::source_for(&contract).unwrap();
        let admitted = choregraph_choreography::admit_source(source).unwrap();
        let mut projected = choregraph_choreography::project_all(&admitted).unwrap();
        assert_eq!(
            input::validate_projected_roles(&contract, &projected),
            Ok(())
        );

        projected.locals.locals.reverse();
        assert_eq!(
            input::validate_projected_roles(&contract, &projected),
            Ok(())
        );

        projected.locals.locals[0].role = choregraph_choreography::RoleId(99);
        assert_eq!(
            input::validate_projected_roles(&contract, &projected),
            Err(crate::choreography::ChoreographyFailure::ProjectionMismatch)
        );
    }
}
