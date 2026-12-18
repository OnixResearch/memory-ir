const ANIMUS_REVISION: &str = "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";
const JOIN_MATERIAL: &[u8] = b"neural-stream.memory-choreography.join.v1";
const SEND_MATERIAL: &[u8] = b"neural-stream.memory-choreography.send.v1";
const RECEIVE_MATERIAL: &[u8] = b"neural-stream.memory-choreography.receive.v1";

/// Capabilities requested from one exact Animus authority unit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeCapabilityRequest {
    /// Request role-join authority.
    pub can_join: bool,
    /// Request message-send authority.
    pub can_send: bool,
    /// Request message-receive authority.
    pub can_receive: bool,
    /// Request exact protected operations.
    pub protected_operations: Vec<neural_stream_memory_ir_core::choreography::OperationIdentity>,
}

/// Inputs for mapping one sealed Animus unit into core authority facts.
pub struct AuthorityBindingRequest<'a> {
    /// Sealed Animus authority unit.
    pub unit: &'a animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit,
    /// Current session state.
    pub state: &'a neural_stream_memory_ir_core::choreography::SessionState,
    /// Actor bound by the authority unit.
    pub actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    /// Role bound by the authority unit.
    pub role: neural_stream_memory_ir_core::choreography::MemoryRole,
    /// Actor location bound by the authority unit.
    pub location: neural_stream_memory_ir_core::choreography::LocationIdentity,
    /// Exact requested capability set.
    pub capabilities: RuntimeCapabilityRequest,
}

/// Bind one sealed Animus unit to exact core authority facts.
pub fn bind_animus_authority(
    request: AuthorityBindingRequest<'_>,
) -> Result<
    neural_stream_memory_ir_core::choreography::AuthorityFacts,
    crate::choreography::ChoreographyFailure,
> {
    let unit = request.unit;
    let is_sealed = unit.state()
        == animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Sealed
        && unit.seal_receipt_identity().is_some();
    let expected_binding =
        authority_binding_identity(request.state, request.actor, request.role, request.location);
    let expected_operations = authority_operation_identities(&request.capabilities)?;
    let mut observed_operations = unit.operation_identities().to_vec();
    observed_operations.sort_unstable();
    let is_session_bound = unit.session_id() == identity_hex(request.state.session());
    let is_lineage_bound =
        unit.session_lineage_identity() == identity_hex(request.state.protocol());
    let is_adapter_bound = unit.adapter_cohort_identity() == authority_adapter_identity();
    let is_runtime_bound = unit.runtime_services_identity() == runtime_services_identity();
    let is_scope_bound = observed_operations == expected_operations;
    if !is_sealed || unit.durable_binding_identity() != expected_binding {
        return Err(crate::choreography::ChoreographyFailure::AuthoritySealMismatch);
    }
    if !is_session_bound || !is_lineage_bound || !is_adapter_bound {
        return Err(crate::choreography::ChoreographyFailure::AuthoritySealMismatch);
    }
    if !is_runtime_bound || !is_scope_bound {
        return Err(crate::choreography::ChoreographyFailure::AuthoritySealMismatch);
    }
    debug_assert!(is_sealed);
    debug_assert!(is_scope_bound);
    let capabilities = neural_stream_memory_ir_core::choreography::CapabilityFacts::new(
        neural_stream_memory_ir_core::choreography::CapabilityDraft {
            can_join: request.capabilities.can_join,
            can_send: request.capabilities.can_send,
            can_receive: request.capabilities.can_receive,
            operations: request.capabilities.protected_operations,
        },
    )?;
    Ok(neural_stream_memory_ir_core::choreography::AuthorityFacts {
        actor: request.actor,
        role: request.role,
        location: request.location,
        session: request.state.session(),
        protocol: request.state.protocol(),
        projection: request.state.projection(),
        epoch: request.state.epoch(),
        runtime_seal: neural_stream_memory_ir_core::choreography::RuntimeSealIdentity::from_bytes(
            parse_hex(unit.unit_identity())?,
        ),
        capabilities,
    })
}

/// Return the exact durable binding for one actor role.
#[must_use]
pub fn authority_binding_identity(
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    location: neural_stream_memory_ir_core::choreography::LocationIdentity,
) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("neural-stream choreography authority v1");
    hasher.update(&state.session().bytes());
    hasher.update(&state.protocol().bytes());
    hasher.update(&state.projection().bytes());
    hasher.update(&state.epoch().value().to_le_bytes());
    hasher.update(&actor.bytes());
    hasher.update(&location.bytes());
    hasher.update(&role_number(role).to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

/// Return sorted Kamacite identities for one requested capability set.
pub fn authority_operation_identities(
    request: &RuntimeCapabilityRequest,
) -> Result<Vec<String>, crate::choreography::ChoreographyFailure> {
    let mut operations = Vec::with_capacity(
        request
            .protected_operations
            .len()
            .checked_add(3)
            .ok_or(crate::choreography::ChoreographyFailure::AuthoritySealMismatch)?,
    );
    if request.can_join {
        operations.push(kamacite_operation(JOIN_MATERIAL));
    }
    if request.can_send {
        operations.push(kamacite_operation(SEND_MATERIAL));
    }
    if request.can_receive {
        operations.push(kamacite_operation(RECEIVE_MATERIAL));
    }
    for operation in &request.protected_operations {
        operations.push(identity_hex(*operation));
    }
    operations.sort_unstable();
    if operations.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(crate::choreography::ChoreographyFailure::AuthoritySealMismatch);
    }
    debug_assert!(operations.len() <= request.protected_operations.len().saturating_add(3));
    debug_assert!(operations.is_sorted());
    Ok(operations)
}

/// Return the exact Choregraph adapter-cohort identity.
#[must_use]
pub fn authority_adapter_identity() -> String {
    source_identity(crate::choreography::CHOREGRAPH_REVISION)
}

/// Return the exact Animus runtime-services identity.
#[must_use]
pub fn runtime_services_identity() -> String {
    source_identity(ANIMUS_REVISION)
}

fn kamacite_operation(material: &[u8]) -> String {
    kamacite_core::compute_identity(kamacite_core::IdentityDomain::EffectOperation, material)
        .hex
        .as_str()
        .to_string()
}

fn source_identity(source: &str) -> String {
    kamacite_core::compute_identity(kamacite_core::IdentityDomain::Source, source.as_bytes())
        .hex
        .as_str()
        .to_string()
}

fn parse_hex(value: &str) -> Result<[u8; 32], crate::choreography::ChoreographyFailure> {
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

fn identity_hex<T>(identity: T) -> String
where
    T: IdentityBytes,
{
    blake3::Hash::from_bytes(identity.identity_bytes())
        .to_hex()
        .to_string()
}

trait IdentityBytes {
    fn identity_bytes(self) -> [u8; 32];
}

impl IdentityBytes for neural_stream_memory_ir_core::choreography::SessionIdentity {
    fn identity_bytes(self) -> [u8; 32] {
        self.bytes()
    }
}

impl IdentityBytes for neural_stream_memory_ir_core::choreography::ProtocolIdentity {
    fn identity_bytes(self) -> [u8; 32] {
        self.bytes()
    }
}

impl IdentityBytes for neural_stream_memory_ir_core::choreography::OperationIdentity {
    fn identity_bytes(self) -> [u8; 32] {
        self.bytes()
    }
}

const fn role_number(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> u32 {
    match role {
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler => 1,
        neural_stream_memory_ir_core::choreography::MemoryRole::Authority => 2,
        neural_stream_memory_ir_core::choreography::MemoryRole::Repository => 3,
        neural_stream_memory_ir_core::choreography::MemoryRole::Publisher => 4,
        neural_stream_memory_ir_core::choreography::MemoryRole::Requester => 5,
        neural_stream_memory_ir_core::choreography::MemoryRole::Executor => 6,
        neural_stream_memory_ir_core::choreography::MemoryRole::Observer => 7,
        neural_stream_memory_ir_core::choreography::MemoryRole::Proposer => 8,
        neural_stream_memory_ir_core::choreography::MemoryRole::Evaluator => 9,
        neural_stream_memory_ir_core::choreography::MemoryRole::Promoter => 10,
        neural_stream_memory_ir_core::choreography::MemoryRole::Detector => 11,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every memory role has a stable, distinct encoding in the authority digest.
    #[test]
    fn memory_role_numbers_are_stable() {
        use neural_stream_memory_ir_core::choreography::MemoryRole;

        assert_eq!(
            [
                role_number(MemoryRole::Compiler),
                role_number(MemoryRole::Authority),
                role_number(MemoryRole::Repository),
                role_number(MemoryRole::Publisher),
                role_number(MemoryRole::Requester),
                role_number(MemoryRole::Executor),
                role_number(MemoryRole::Observer),
                role_number(MemoryRole::Proposer),
                role_number(MemoryRole::Evaluator),
                role_number(MemoryRole::Promoter),
                role_number(MemoryRole::Detector),
            ],
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
        );
    }

    // Hex identity input must contain exactly 64 ASCII hex bytes.
    #[test]
    fn hex_parser_rejects_wrong_length() {
        assert_eq!(
            parse_hex("abc"),
            Err(crate::choreography::ChoreographyFailure::Identity)
        );
    }

    // A 64-byte ASCII input with non-hex characters is an identity error.
    #[test]
    fn hex_parser_rejects_nonhexadecimal_bytes() {
        assert_eq!(
            parse_hex(&"g".repeat(64)),
            Err(crate::choreography::ChoreographyFailure::Identity)
        );
    }

    // Every decoded byte is retained in the resulting identity.
    #[test]
    fn hex_parser_decodes_all_bytes() {
        assert_eq!(parse_hex(&"ab".repeat(32)), Ok([0xab; 32]));
    }
}
