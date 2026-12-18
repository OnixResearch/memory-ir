const ANIMUS_REVISION: &str = "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";
const EFFECT_FAMILY: &[u8] = b"neural-stream.memory-repository-effects.v1";

#[derive(Clone, Copy)]
pub(crate) struct OperationDraft {
    input: &'static str,
    output: &'static str,
    behavior: &'static str,
}

const OPERATIONS: [OperationDraft; 3] = [
    OperationDraft {
        input: "repository-transaction-plan",
        output: "durable-commit-observation",
        behavior: "neural-stream.memory-repository.commit.v1",
    },
    OperationDraft {
        input: "active-epoch-publication-request",
        output: "active-epoch-publication-observation",
        behavior: "neural-stream.memory-repository.publish-active.v1",
    },
    OperationDraft {
        input: "retained-epoch-rollback-plan",
        output: "rollback-publication-observation",
        behavior: "neural-stream.memory-repository.rollback.v1",
    },
];

/// Exact Kamacite semantic-operation identities required by repository effects.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct OperationIdentities {
    /// Atomic commit operation.
    pub commit: String,
    /// Active-pointer publication operation.
    pub publish: String,
    /// Rollback transition operation.
    pub rollback: String,
}

/// Return the exact semantic-operation cohort for repository effects.
pub fn operation_identities() -> Result<OperationIdentities, super::issue::ExecutionFailure> {
    Ok(OperationIdentities {
        commit: operation_identity(OPERATIONS[0])?,
        publish: operation_identity(OPERATIONS[1])?,
        rollback: operation_identity(OPERATIONS[2])?,
    })
}

/// Named external facts used to bind one Animus authority unit.
pub struct AuthorityBindingRequest<'a> {
    /// Sealed per-dispatch authority unit.
    pub unit: &'a animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit,
    /// Exact durable application binding.
    pub expected_binding: &'a str,
    /// Exact operation scope required by the request.
    pub required_operations: &'a [String],
    /// Time at which authority was observed.
    pub observed_at: i64,
    /// Current time supplied by the shell.
    pub current_time: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
}

/// Bind one sealed Animus authority unit to explicit core authority facts.
pub fn bind_animus_authority(
    request: AuthorityBindingRequest<'_>,
) -> Result<super::ports::AuthorityObservation, super::issue::ExecutionFailure> {
    let unit = request.unit;
    let is_sealed = unit.state()
        == animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Sealed
        && unit.seal_receipt_identity().is_some();
    let mut observed_operations = unit.operation_identities().to_vec();
    let mut expected_operations = request.required_operations.to_vec();
    observed_operations.sort();
    expected_operations.sort();
    let is_exact_scope = observed_operations == expected_operations;
    let is_binding_exact = unit.durable_binding_identity() == request.expected_binding;
    if !is_sealed || !is_exact_scope || !is_binding_exact {
        return Err(super::issue::ExecutionFailure::AuthoritySealMismatch);
    }
    debug_assert!(is_sealed);
    debug_assert!(is_exact_scope);
    let decision_identity = parse_identity(unit.unit_identity())?;
    let operations = operation_identities()?;
    let can_rollback = request.required_operations.contains(&operations.rollback);
    Ok(super::ports::AuthorityObservation {
        facts: neural_stream_memory_ir_store_core::store::AuthorityFacts {
            decision_identity,
            can_commit: request.required_operations.contains(&operations.commit),
            can_publish: request.required_operations.contains(&operations.publish),
            can_rollback,
            observed_at: request.observed_at,
            valid_until: request.valid_until,
        },
        binding_identity: unit.durable_binding_identity().to_string(),
        current_time: request.current_time,
    })
}

pub(crate) fn operation_identity(
    draft: OperationDraft,
) -> Result<String, super::issue::ExecutionFailure> {
    debug_assert!(!draft.input.is_empty());
    debug_assert!(!draft.output.is_empty());
    let descriptor = kamacite_core::SemanticOperationDescriptor {
        schema_version: kamacite_core::SEMANTIC_OPERATION_SCHEMA_VERSION,
        effect_family_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::AlgebraicEffect,
            EFFECT_FAMILY,
        ),
        parameter_schema_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::CanonicalValue,
            draft.input.as_bytes(),
        ),
        result_schema_identity: kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::CanonicalValue,
            draft.output.as_bytes(),
        ),
        continuation_contract: kamacite_core::ContinuationContract::None,
        replay_class: kamacite_core::ReplayClass::Recorded,
        dependency_identities: vec![kamacite_core::compute_identity(
            kamacite_core::IdentityDomain::Source,
            ANIMUS_REVISION.as_bytes(),
        )],
        implementation: kamacite_core::OperationImplementation::DefaultBehavior(
            kamacite_core::compute_identity(
                kamacite_core::IdentityDomain::CanonicalValue,
                draft.behavior.as_bytes(),
            ),
        ),
    };
    let identified = kamacite_core::identify_semantic_operation(&descriptor)
        .map_err(|_error| super::issue::ExecutionFailure::KamaciteSemanticOperation)?;
    Ok(identified.identity.to_wire().hex.as_str().to_string())
}

pub(crate) fn parse_identity(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::issue::ExecutionFailure>
{
    if value.len() != 64 || !value.is_ascii() {
        return Err(super::issue::ExecutionFailure::AuthoritySealMismatch);
    }
    let mut bytes = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = core::str::from_utf8(chunk)
            .map_err(|_error| super::issue::ExecutionFailure::AuthoritySealMismatch)?;
        bytes[index] = u8::from_str_radix(text, 16)
            .map_err(|_error| super::issue::ExecutionFailure::AuthoritySealMismatch)?;
    }
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(bytes))
}
