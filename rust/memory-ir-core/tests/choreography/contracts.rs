#[test]
fn four_protocols_have_fixed_routes_and_one_protected_boundary() -> crate::support::TestResult {
    for kind in [
        crate::support::CriticalProtocol::MemoryPublication,
        crate::support::CriticalProtocol::ToolEffect,
        crate::support::CriticalProtocol::CandidatePromotion,
        crate::support::CriticalProtocol::EvidenceInvalidation,
    ] {
        let contract = crate::support::contract(kind)?;
        assert_eq!(contract.participants().len(), 4);
        assert_eq!(contract.routes().len(), 4);
        assert_eq!(contract.terminals().len(), 2);
        assert_eq!(
            contract
                .routes()
                .iter()
                .filter(|route| route.protected_operation().is_some())
                .count(),
            1
        );
    }
    Ok(())
}

// A contract exposes its complete participant set in deterministic role order.
#[test]
fn protocol_participants_are_complete_and_sorted() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{CriticalProtocol, MemoryRole};

    let cases = [
        (
            CriticalProtocol::MemoryPublication,
            vec![
                MemoryRole::Compiler,
                MemoryRole::Authority,
                MemoryRole::Repository,
                MemoryRole::Publisher,
            ],
        ),
        (
            CriticalProtocol::ToolEffect,
            vec![
                MemoryRole::Authority,
                MemoryRole::Requester,
                MemoryRole::Executor,
                MemoryRole::Observer,
            ],
        ),
        (
            CriticalProtocol::CandidatePromotion,
            vec![
                MemoryRole::Authority,
                MemoryRole::Proposer,
                MemoryRole::Evaluator,
                MemoryRole::Promoter,
            ],
        ),
        (
            CriticalProtocol::EvidenceInvalidation,
            vec![
                MemoryRole::Compiler,
                MemoryRole::Authority,
                MemoryRole::Repository,
                MemoryRole::Detector,
            ],
        ),
    ];
    for (kind, expected) in cases {
        let contract = crate::support::contract(kind)?;
        assert_eq!(contract.participants(), expected.as_slice());
    }
    Ok(())
}

#[test]
fn join_requires_declared_role_current_binding_and_join_authority() -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::MemoryPublication)?;
    let state = crate::support::new_state(&contract)?;
    let denied = crate::support::authority(
        &state,
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler,
        crate::support::without_join()?,
    );
    let request = neural_stream_memory_ir_core::choreography::JoinRequest {
        actor: crate::support::actor(
            neural_stream_memory_ir_core::choreography::MemoryRole::Compiler,
        ),
        role: neural_stream_memory_ir_core::choreography::MemoryRole::Compiler,
        location: crate::support::location(
            neural_stream_memory_ir_core::choreography::MemoryRole::Compiler,
        ),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    assert_eq!(
        neural_stream_memory_ir_core::choreography::decide_join(
            &state, &contract, request, &denied,
        ),
        Err(crate::support::ProtocolError::AuthorityMissing)
    );
    let permitted = crate::support::authority(
        &state,
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler,
        crate::support::full_capabilities(Vec::new())?,
    );
    assert_location_mismatch(&state, &contract, request, &permitted);

    let undeclared = neural_stream_memory_ir_core::choreography::JoinRequest {
        actor: crate::support::actor(
            neural_stream_memory_ir_core::choreography::MemoryRole::Proposer,
        ),
        role: neural_stream_memory_ir_core::choreography::MemoryRole::Proposer,
        location: crate::support::location(
            neural_stream_memory_ir_core::choreography::MemoryRole::Proposer,
        ),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let facts = crate::support::authority(
        &state,
        neural_stream_memory_ir_core::choreography::MemoryRole::Proposer,
        crate::support::full_capabilities(Vec::new())?,
    );
    assert_eq!(
        neural_stream_memory_ir_core::choreography::decide_join(
            &state, &contract, undeclared, &facts,
        ),
        Err(crate::support::ProtocolError::RoleNotDeclared)
    );
    Ok(())
}

fn assert_location_mismatch(
    state: &crate::support::SessionState,
    contract: &crate::support::ProtocolContract,
    request: neural_stream_memory_ir_core::choreography::JoinRequest,
    authority: &crate::support::AuthorityFacts,
) {
    let wrong_location = neural_stream_memory_ir_core::choreography::JoinRequest {
        location: neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes(
            [99; 32],
        ),
        ..request
    };
    assert_ne!(wrong_location.location, request.location);
    assert_eq!(
        neural_stream_memory_ir_core::choreography::decide_join(
            state,
            contract,
            wrong_location,
            authority,
        ),
        Err(crate::support::ProtocolError::AuthorityBindingMismatch)
    );
}

#[test]
fn invalid_protocol_identity_sets_fail_closed() {
    let duplicate = crate::support::MessageTypeIdentity::from_bytes([50; 32]);
    assert_eq!(duplicate.bytes(), [50; 32]);
    assert_eq!(
        crate::support::ProtocolContract::new(
            crate::support::CriticalProtocol::MemoryPublication,
            1,
            neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
                protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes(
                    [20; 32]
                ),
                projection:
                    neural_stream_memory_ir_core::choreography::ProjectionIdentity::from_bytes(
                        [30; 32]
                    ),
                messages: [duplicate; 4],
                protected_operation: crate::support::operation(),
            },
        ),
        Err(crate::support::ProtocolError::DuplicateMessageType)
    );
}

// Each protocol binds its own route shapes, and a zero version is unknown.
#[test]
fn protocol_shapes_are_distinct_and_version_zero_is_unknown() -> crate::support::TestResult {
    use crate::support::{contract, CriticalProtocol};
    use neural_stream_memory_ir_core::choreography::{
        MemoryRole, ProjectionIdentity, ProtocolBindingDraft, ProtocolContract, ProtocolError,
        ProtocolIdentity,
    };

    let publication = contract(CriticalProtocol::MemoryPublication)?;
    let invalidation = contract(CriticalProtocol::EvidenceInvalidation)?;
    let route_of = |contract: &ProtocolContract| {
        contract
            .routes()
            .iter()
            .map(|route| (route.from(), route.to()))
            .collect::<Vec<_>>()
    };
    assert_ne!(route_of(&publication), route_of(&invalidation));
    assert!(
        publication
            .routes()
            .iter()
            .any(|route| route.from() == MemoryRole::Repository
                && route.to() == MemoryRole::Publisher)
    );
    assert!(invalidation
        .routes()
        .iter()
        .any(|route| route.from() == MemoryRole::Detector && route.to() == MemoryRole::Repository));

    let draft = ProtocolBindingDraft {
        protocol: ProtocolIdentity::from_bytes([20; 32]),
        projection: ProjectionIdentity::from_bytes([30; 32]),
        messages: [
            neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes([50; 32]),
            neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes([51; 32]),
            neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes([52; 32]),
            neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes([53; 32]),
        ],
        protected_operation: crate::support::operation(),
    };
    assert_eq!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 0, draft),
        Err(ProtocolError::InvalidVersion)
    );
    Ok(())
}

// Rejoining a role succeeds only for the same actor and location; another actor or
// location for an occupied role is refused.
#[test]
fn rejoining_requires_the_same_actor_and_location() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, ActorIdentity, JoinDecision, JoinRequest, LocationIdentity, MemoryRole,
        ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::MemoryPublication)?;
    let state = crate::support::new_state(&contract)?;
    let role = MemoryRole::Compiler;
    let facts = crate::support::authority(
        &state,
        role,
        crate::support::full_capabilities(vec![crate::support::operation()])?,
    );
    let request = JoinRequest {
        actor: crate::support::actor(role),
        role,
        location: crate::support::location(role),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let joined = match decide_join(&state, &contract, request, &facts)? {
        JoinDecision::Joined(next) => next,
        JoinDecision::Existing(_) => return Err(ProtocolError::RoleOccupied),
    };
    assert_eq!(
        decide_join(&joined, &contract, request, &facts)?,
        JoinDecision::Existing(joined.clone())
    );

    // The authority adapter observes the newcomer, so the facts match the request
    // and only the occupied-role comparison can refuse it.
    let mut other_actor = request;
    other_actor.actor = ActorIdentity::from_bytes([90; 32]);
    let mut actor_facts = facts.clone();
    actor_facts.actor = other_actor.actor;
    assert_eq!(
        decide_join(&joined, &contract, other_actor, &actor_facts),
        Err(ProtocolError::RoleOccupied)
    );
    let mut other_location = request;
    other_location.location = LocationIdentity::from_bytes([91; 32]);
    let mut location_facts = facts;
    location_facts.location = other_location.location;
    assert_eq!(
        decide_join(&joined, &contract, other_location, &location_facts),
        Err(ProtocolError::RoleOccupied)
    );
    Ok(())
}

// Capability operations must be present, unique (a repeat is a duplicate
// wherever it appears), and stored in the exact order the permit lookup relies
// on (sorted).
#[test]
fn capability_operations_are_validated_and_sorted() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        CapabilityDraft, CapabilityFacts, OperationIdentity, ProtocolError,
    };

    let draft = |operations: Vec<OperationIdentity>| CapabilityDraft {
        can_join: false,
        can_send: false,
        can_receive: true,
        operations,
    };
    assert_eq!(
        CapabilityFacts::new(draft(vec![OperationIdentity::from_bytes([0; 32])])),
        Err(ProtocolError::InvalidIdentity {
            field: "authority-operation"
        })
    );
    assert_eq!(
        CapabilityFacts::new(draft(vec![
            crate::support::operation(),
            crate::support::operation()
        ])),
        Err(ProtocolError::DuplicateOperation)
    );
    assert_eq!(
        CapabilityFacts::new(draft(vec![
            OperationIdentity::from_bytes([20; 32]),
            OperationIdentity::from_bytes([10; 32]),
            OperationIdentity::from_bytes([20; 32]),
        ])),
        Err(ProtocolError::DuplicateOperation)
    );
    let unsorted = CapabilityFacts::new(draft(vec![
        OperationIdentity::from_bytes([20; 32]),
        OperationIdentity::from_bytes([10; 32]),
    ]))?;
    assert_eq!(
        unsorted
            .operations()
            .iter()
            .map(|operation| operation.bytes()[0])
            .collect::<Vec<_>>(),
        [10, 20]
    );
    Ok(())
}

// An empty session needs a present session and checkpoint identity.
#[test]
fn session_construction_requires_present_identities() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        CheckpointIdentity, ProtocolError, SessionIdentity, SessionState,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let epoch = crate::support::epoch(1)?;
    let checkpoint = CheckpointIdentity::from_bytes([61; 32]);
    assert_eq!(
        SessionState::new(
            &contract,
            SessionIdentity::from_bytes([0; 32]),
            epoch,
            checkpoint
        ),
        Err(ProtocolError::InvalidIdentity { field: "session" })
    );
    assert_eq!(
        SessionState::new(
            &contract,
            SessionIdentity::from_bytes([60; 32]),
            epoch,
            CheckpointIdentity::from_bytes([0; 32])
        ),
        Err(ProtocolError::InvalidIdentity {
            field: "checkpoint"
        })
    );
    Ok(())
}

// Every identity a protocol binding names must be present, message types included,
// and a protocol epoch starts at one.
#[test]
fn protocol_identities_and_messages_must_be_present() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        CriticalProtocol, MessageTypeIdentity, ProjectionIdentity, ProtocolBindingDraft,
        ProtocolContract, ProtocolEpoch, ProtocolError, ProtocolIdentity,
    };

    let draft = || ProtocolBindingDraft {
        protocol: ProtocolIdentity::from_bytes([20; 32]),
        projection: ProjectionIdentity::from_bytes([30; 32]),
        messages: [
            MessageTypeIdentity::from_bytes([50; 32]),
            MessageTypeIdentity::from_bytes([51; 32]),
            MessageTypeIdentity::from_bytes([52; 32]),
            MessageTypeIdentity::from_bytes([53; 32]),
        ],
        protected_operation: crate::support::operation(),
    };
    assert!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 1, draft()).is_ok(),
        "reference draft must bind"
    );

    let mut no_protocol = draft();
    no_protocol.protocol = ProtocolIdentity::from_bytes([0; 32]);
    assert_eq!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 1, no_protocol),
        Err(ProtocolError::InvalidIdentity { field: "protocol" })
    );

    let mut no_projection = draft();
    no_projection.projection = ProjectionIdentity::from_bytes([0; 32]);
    assert_eq!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 1, no_projection),
        Err(ProtocolError::InvalidIdentity {
            field: "projection"
        })
    );

    let mut no_operation = draft();
    no_operation.protected_operation =
        neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes([0; 32]);
    assert_eq!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 1, no_operation),
        Err(ProtocolError::InvalidIdentity {
            field: "protected-operation"
        })
    );

    let mut no_message = draft();
    no_message.messages[2] = MessageTypeIdentity::from_bytes([0; 32]);
    assert_eq!(
        ProtocolContract::new(CriticalProtocol::MemoryPublication, 1, no_message),
        Err(ProtocolError::InvalidIdentity {
            field: "message-type"
        })
    );

    assert_eq!(ProtocolEpoch::new(0), Err(ProtocolError::InvalidEpoch));
    assert!(ProtocolEpoch::new(1).is_ok());
    Ok(())
}
