/// Adapter rejection before any domain authority facts are admitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingFailure {
    /// The pinned semantic-operation adapter rejected its descriptor.
    SemanticOperation,
    /// The external seal is unsealed, malformed, or bound to another scope.
    SealMismatch,
}

/// Current external observations for an exact Animus dispatch seal.
pub struct BindingRequest<'a> {
    /// The authenticated unit from the configured external authority service.
    pub unit: &'a animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit,
    /// Exact command the application is about to dispatch.
    pub command: neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan,
    /// Live repository and time facts, independently obtained by the shell.
    pub current: CurrentFacts,
}

/// Host facts not established merely by an Animus seal's structure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CurrentFacts {
    /// Current repository observation.
    pub snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot,
    /// Current revocation/enforcement decision, obtained externally.
    pub allowed: bool,
    /// Observation time.
    pub observed_at: i64,
    /// Current host time.
    pub current_time: i64,
    /// Exclusive external grant expiry.
    pub valid_until: i64,
}

/// Translate the existing pinned Animus seal, without manufacturing authority.
/// The core still checks freshness, snapshot drift, denial, and step ordering.
pub fn bind_animus_authority(
    request: BindingRequest<'_>,
) -> Result<neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts, BindingFailure>
{
    let unit = request.unit;
    let command = request.command;
    let binding = super::binding_identity(command);
    let operation = super::operation_identity(command.step)?;
    let resource = super::descriptor::hex(command.scope.manifest);
    let is_exact = unit.durable_binding_identity() == binding
        && unit.session_id() == super::descriptor::hex(command.scope.request.identity)
        && unit.dispatch_id() == binding
        && unit.operation_identities() == [operation]
        && unit.resource_identities() == [resource]
        && unit.adapter_cohort_identity() == super::descriptor::hex(command.scope.request.cohort)
        && unit.resource_profile_identity()
            == super::descriptor::hex(command.scope.request.resources)
        && unit.resource_budget_identity() == super::descriptor::hex(command.scope.request.budget);
    let is_sealed = unit.state()
        == animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Sealed
        && unit.seal_receipt_identity().is_some();
    if !is_exact || !is_sealed {
        return Err(BindingFailure::SealMismatch);
    }
    let identity = blake3::Hash::from_hex(unit.unit_identity())
        .map_err(|_error| BindingFailure::SealMismatch)?;
    debug_assert!(is_sealed);
    debug_assert!(is_exact);
    Ok(
        neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts {
            command,
            snapshot: request.current.snapshot,
            decision: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *identity.as_bytes(),
            ),
            allowed: request.current.allowed,
            observed_at: request.current.observed_at,
            current_time: request.current.current_time,
            valid_until: request.current.valid_until,
        },
    )
}
