pub type ActorIdentity = neural_stream_memory_ir_core::choreography::ActorIdentity;
pub type AuthorityFacts = neural_stream_memory_ir_core::choreography::AuthorityFacts;
pub type CapabilityFacts = neural_stream_memory_ir_core::choreography::CapabilityFacts;
pub type CriticalProtocol = neural_stream_memory_ir_core::choreography::CriticalProtocol;
pub type DeliveryDecision = neural_stream_memory_ir_core::choreography::DeliveryDecision;
pub type DeliveryRequest = neural_stream_memory_ir_core::choreography::DeliveryRequest;
pub type MessagePlan = neural_stream_memory_ir_core::choreography::MessagePlan;
pub type MessageRoute = neural_stream_memory_ir_core::choreography::MessageRoute;
pub type MessageTypeIdentity = neural_stream_memory_ir_core::choreography::MessageTypeIdentity;
pub type OperationIdentity = neural_stream_memory_ir_core::choreography::OperationIdentity;
pub type ProtocolContract = neural_stream_memory_ir_core::choreography::ProtocolContract;
pub type ProtocolEpoch = neural_stream_memory_ir_core::choreography::ProtocolEpoch;
pub type ProtocolError = neural_stream_memory_ir_core::choreography::ProtocolError;
pub type SessionState = neural_stream_memory_ir_core::choreography::SessionState;
pub type TestResult = Result<(), ProtocolError>;

pub const fn actor(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> ActorIdentity {
    ActorIdentity::from_bytes([role_seed(role); 32])
}

pub const fn location(
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> neural_stream_memory_ir_core::choreography::LocationIdentity {
    neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes(
        [role_seed(role).saturating_add(100); 32],
    )
}

pub const fn operation() -> OperationIdentity {
    OperationIdentity::from_bytes([40; 32])
}

pub fn epoch(value: u64) -> Result<ProtocolEpoch, ProtocolError> {
    ProtocolEpoch::new(value)
}

pub fn contract(kind: CriticalProtocol) -> Result<ProtocolContract, ProtocolError> {
    let kind_seed = protocol_seed(kind);
    let contract = ProtocolContract::new(
        kind,
        1,
        neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
            protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes(
                [20_u8.saturating_add(kind_seed); 32],
            ),
            projection: neural_stream_memory_ir_core::choreography::ProjectionIdentity::from_bytes(
                [30_u8.saturating_add(kind_seed); 32],
            ),
            messages: [
                MessageTypeIdentity::from_bytes([50; 32]),
                MessageTypeIdentity::from_bytes([51; 32]),
                MessageTypeIdentity::from_bytes([52; 32]),
                MessageTypeIdentity::from_bytes([53; 32]),
            ],
            protected_operation: operation(),
        },
    )?;
    debug_assert_eq!(contract.routes().len(), 4);
    debug_assert_eq!(contract.participants().len(), 4);
    Ok(contract)
}

pub fn full_capabilities(
    operations: Vec<OperationIdentity>,
) -> Result<CapabilityFacts, ProtocolError> {
    CapabilityFacts::new(
        neural_stream_memory_ir_core::choreography::CapabilityDraft {
            can_join: true,
            can_send: true,
            can_receive: true,
            operations,
        },
    )
}

pub fn without_join() -> Result<CapabilityFacts, ProtocolError> {
    CapabilityFacts::new(
        neural_stream_memory_ir_core::choreography::CapabilityDraft {
            can_join: false,
            can_send: true,
            can_receive: true,
            operations: Vec::new(),
        },
    )
}

pub fn sender_capabilities() -> Result<CapabilityFacts, ProtocolError> {
    CapabilityFacts::new(
        neural_stream_memory_ir_core::choreography::CapabilityDraft {
            can_join: false,
            can_send: true,
            can_receive: false,
            operations: Vec::new(),
        },
    )
}

pub fn receiver_capabilities(
    operations: Vec<OperationIdentity>,
) -> Result<CapabilityFacts, ProtocolError> {
    CapabilityFacts::new(
        neural_stream_memory_ir_core::choreography::CapabilityDraft {
            can_join: false,
            can_send: false,
            can_receive: true,
            operations,
        },
    )
}

pub fn authority(
    state: &SessionState,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    capability_facts: CapabilityFacts,
) -> AuthorityFacts {
    AuthorityFacts {
        actor: actor(role),
        role,
        location: location(role),
        session: state.session(),
        protocol: state.protocol(),
        projection: state.projection(),
        epoch: state.epoch(),
        runtime_seal: neural_stream_memory_ir_core::choreography::RuntimeSealIdentity::from_bytes(
            [70_u8.saturating_add(role_seed(role)); 32],
        ),
        capabilities: capability_facts,
    }
}

pub fn new_state(contract: &ProtocolContract) -> Result<SessionState, ProtocolError> {
    SessionState::new(
        contract,
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([60; 32]),
        epoch(1)?,
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([61; 32]),
    )
}

pub fn joined_state(contract: &ProtocolContract) -> Result<SessionState, ProtocolError> {
    let mut state = new_state(contract)?;
    for role in contract.participants() {
        let facts = authority(&state, *role, full_capabilities(vec![operation()])?);
        state = match neural_stream_memory_ir_core::choreography::decide_join(
            &state,
            contract,
            neural_stream_memory_ir_core::choreography::JoinRequest {
                actor: actor(*role),
                role: *role,
                location: location(*role),
                session: state.session(),
                protocol: state.protocol(),
                epoch: state.epoch(),
            },
            &facts,
        )? {
            neural_stream_memory_ir_core::choreography::JoinDecision::Joined(next)
            | neural_stream_memory_ir_core::choreography::JoinDecision::Existing(next) => next,
        };
    }
    debug_assert_eq!(state.participants().len(), contract.participants().len());
    debug_assert!(contract.participants().iter().all(|role| state
        .participants()
        .iter()
        .any(|binding| binding.role == *role)));
    Ok(state)
}

pub fn delivery(
    state: &SessionState,
    route: MessageRoute,
    idempotency_seed: u8,
) -> DeliveryRequest {
    DeliveryRequest {
        sender_actor: actor(route.from()),
        receiver_actor: actor(route.to()),
        from: route.from(),
        to: route.to(),
        kind: route.kind(),
        message_type: route.message_type(),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
        idempotency: neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
            [idempotency_seed; 32],
        ),
    }
}

pub fn deliver(
    state: &SessionState,
    contract: &ProtocolContract,
    route: MessageRoute,
    seed: u8,
) -> Result<(SessionState, MessagePlan), ProtocolError> {
    let sender = authority(state, route.from(), sender_capabilities()?);
    let receiver = authority(state, route.to(), receiver_capabilities(vec![operation()])?);
    debug_assert_eq!(route.from(), sender.role);
    debug_assert_eq!(route.to(), receiver.role);
    match neural_stream_memory_ir_core::choreography::plan_delivery(
        state,
        contract,
        delivery(state, route, seed),
        &sender,
        &receiver,
    )? {
        DeliveryDecision::Deliver { next, plan } => Ok((*next, plan)),
        DeliveryDecision::PendingReplay(_) | DeliveryDecision::PriorAcknowledgement(_) => {
            Err(ProtocolError::ConflictingReplay)
        }
    }
}

const fn protocol_seed(kind: CriticalProtocol) -> u8 {
    match kind {
        CriticalProtocol::MemoryPublication => 1,
        CriticalProtocol::ToolEffect => 2,
        CriticalProtocol::CandidatePromotion => 3,
        CriticalProtocol::EvidenceInvalidation => 4,
    }
}

const fn role_seed(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> u8 {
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
