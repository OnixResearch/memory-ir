const ANIMUS_REVISION: &[u8] = b"4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";

/// Exact semantic operation for one quiescence step. It grants no capability.
pub fn operation_identity(
    step: neural_stream_memory_ir_core::materialization::quiescence::Step,
) -> Result<String, super::BindingFailure> {
    let (input, output, behavior) = operation_material(step);
    let descriptor = kamacite_core::SemanticOperationDescriptor {
        schema_version: kamacite_core::SEMANTIC_OPERATION_SCHEMA_VERSION,
        effect_family_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::AlgebraicEffect,
            b"neural-stream.parametric-quiescence.v1",
        ),
        parameter_schema_identity: canonical(input),
        result_schema_identity: canonical(output),
        continuation_contract: kamacite_core::ContinuationContract::None,
        replay_class: kamacite_core::ReplayClass::Recorded,
        dependency_identities: vec![kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::Source,
            ANIMUS_REVISION,
        )],
        implementation: kamacite_core::OperationImplementation::DefaultBehavior(canonical(
            behavior,
        )),
    };
    let identified = kamacite_core::identify_semantic_operation(&descriptor)
        .map_err(|_error| super::BindingFailure::SemanticOperation)?;
    debug_assert!(!input.is_empty());
    debug_assert!(!output.is_empty());
    Ok(identified.identity.to_wire().hex.as_str().to_string())
}

const fn operation_material(
    step: neural_stream_memory_ir_core::materialization::quiescence::Step,
) -> (&'static [u8], &'static [u8], &'static [u8]) {
    match step {
        neural_stream_memory_ir_core::materialization::quiescence::Step::FenceRoutes => (
            b"quiescence-fence-command.v1",
            b"routes-fenced-observation.v1",
            b"neural-stream.parametric.fence.v1",
        ),
        neural_stream_memory_ir_core::materialization::quiescence::Step::DisableAdapter => (
            b"quiescence-disable-command.v1",
            b"adapter-drained-observation.v1",
            b"neural-stream.parametric.disable.v1",
        ),
        neural_stream_memory_ir_core::materialization::quiescence::Step::ObserveFallback => (
            b"quiescence-fallback-command.v1",
            b"fallback-execution-observation.v1",
            b"neural-stream.parametric.fallback.v1",
        ),
    }
}

fn canonical(material: &[u8]) -> kamacite_core::WireIdentity {
    kamacite_core::compute_identity(kamacite_core::IdentityDomain::CanonicalValue, material)
}

/// Content-bound command identity with fixed-width fields and explicit tags.
/// This is the idempotency key, independent of renewable authority decisions.
#[must_use]
pub fn binding_identity(
    command: neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan,
) -> String {
    let scope = command.scope;
    let request = scope.request;
    let fields = [
        request.identity,
        request.snapshot.epoch,
        request.snapshot.identity,
        request.snapshot.policy,
        request.cohort,
        request.resources,
        request.budget,
        scope.manifest,
        scope.fallback.identity,
        scope.fallback.disable_verification,
    ];
    let mut hasher = blake3::Hasher::new_derive_key("neural-stream parametric quiescence v1");
    for field in fields {
        hasher.update(&field.digest_bytes());
    }
    let step = match command.step {
        neural_stream_memory_ir_core::materialization::quiescence::Step::FenceRoutes => 1_u8,
        neural_stream_memory_ir_core::materialization::quiescence::Step::DisableAdapter => 2,
        neural_stream_memory_ir_core::materialization::quiescence::Step::ObserveFallback => 3,
    };
    let fallback = match scope.fallback.kind {
        neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory => 1_u8,
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase => 2,
    };
    hasher.update(&[step, fallback, u8::from(command.previous.is_some())]);
    if let Some(previous) = command.previous {
        hasher.update(&previous.digest_bytes());
    }
    debug_assert!(step > 0);
    debug_assert!(fallback > 0);
    hasher.finalize().to_hex().to_string()
}

pub(super) fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
