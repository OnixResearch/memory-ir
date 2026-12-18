#[test]
fn delivery_is_typed_authority_bound_and_idempotent() -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    let mut wrong = crate::support::delivery(&state, route, 80);
    wrong.message_type = crate::support::MessageTypeIdentity::from_bytes([99; 32]);
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_delivery(
            &state, &contract, wrong, &sender, &receiver,
        ),
        Err(crate::support::ProtocolError::RouteNotDeclared)
    );

    let (pending, plan) = crate::support::deliver(&state, &contract, route, 80)?;
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_delivery(
            &pending,
            &contract,
            crate::support::delivery(&pending, route, 80),
            &sender,
            &receiver,
        ),
        Ok(crate::support::DeliveryDecision::PendingReplay(plan))
    );
    let acknowledged = neural_stream_memory_ir_core::choreography::record_acknowledgement(
        &pending,
        plan,
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([81; 32]),
    )?;
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_delivery(
            &acknowledged,
            &contract,
            crate::support::delivery(&acknowledged, route, 80),
            &sender,
            &receiver,
        ),
        Ok(crate::support::DeliveryDecision::PriorAcknowledgement(
            neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([81; 32])
        ))
    );
    Ok(())
}

#[test]
fn protected_effect_needs_current_authority_and_prior_observation_prevents_repeat(
) -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, plan) = crate::support::deliver(&state, &contract, protected, 82)?;
    let denied = crate::support::authority(
        &pending,
        protected.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_effect(&pending, plan, &denied),
        Err(crate::support::ProtocolError::AuthorityMissing)
    );
    let permitted = crate::support::authority(
        &pending,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert!(matches!(
        neural_stream_memory_ir_core::choreography::plan_effect(&pending, plan, &permitted)?,
        neural_stream_memory_ir_core::choreography::EffectDecision::Execute(_)
    ));
    let observed = neural_stream_memory_ir_core::choreography::ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([83; 32]),
    )?;
    let observed_state =
        neural_stream_memory_ir_core::choreography::record_effect(&pending, observed)?;
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_effect(&observed_state, plan, &permitted,),
        Ok(neural_stream_memory_ir_core::choreography::EffectDecision::PriorObservation(observed))
    );
    Ok(())
}

#[test]
fn recovery_rebinds_epoch_replays_pending_and_suppresses_observed_effect(
) -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let (pending, ordinary_plan) =
        crate::support::deliver(&state, &contract, contract.routes()[0], 84)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, protected_plan) = crate::support::deliver(&pending, &contract, protected, 85)?;
    let observed = neural_stream_memory_ir_core::choreography::ObservedEffect::new(
        protected_plan.idempotency(),
        crate::support::operation(),
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([86; 32]),
    )?;
    let pending = neural_stream_memory_ir_core::choreography::record_effect(&pending, observed)?;
    let request = neural_stream_memory_ir_core::choreography::RecoveryRequest {
        session: pending.session(),
        protocol: pending.protocol(),
        current_epoch: pending.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: pending.checkpoint(),
        next_checkpoint: neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes(
            [87; 32],
        ),
        failed_role: neural_stream_memory_ir_core::choreography::MemoryRole::Executor,
        failed_actor: crate::support::actor(
            neural_stream_memory_ir_core::choreography::MemoryRole::Executor,
        ),
        replacement_actor: neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes(
            [88; 32],
        ),
        replacement_location:
            neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes([89; 32]),
    };
    let recovery =
        neural_stream_memory_ir_core::choreography::plan_recovery(&pending, &contract, request)?;
    assert_eq!(recovery.state().epoch(), crate::support::epoch(2)?);
    assert_eq!(recovery.replay().len(), 1);
    assert_eq!(
        recovery.replay()[0].idempotency(),
        ordinary_plan.idempotency()
    );
    assert_eq!(recovery.suppressed().len(), 1);
    assert_eq!(recovery.suppressed()[0].receipt, observed.receipt());
    assert_replacement_location(&recovery);

    let old_sender = crate::support::authority(
        &pending,
        ordinary_plan.from(),
        crate::support::sender_capabilities()?,
    );
    let old_receiver = crate::support::authority(
        &pending,
        ordinary_plan.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        neural_stream_memory_ir_core::choreography::plan_delivery(
            recovery.state(),
            &contract,
            crate::support::delivery(&pending, contract.routes()[0], 84),
            &old_sender,
            &old_receiver,
        ),
        Err(crate::support::ProtocolError::EpochMismatch)
    );
    Ok(())
}

pub fn assert_replacement_location(
    recovery: &neural_stream_memory_ir_core::choreography::RecoveryPlan,
) {
    assert!(recovery.state().participants().iter().any(|binding| {
        binding.role == neural_stream_memory_ir_core::choreography::MemoryRole::Executor
            && binding.location
                == neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes(
                    [89; 32],
                )
    }));
}

// Recovery is epoch-fenced and role-separating: a foreign session, a skipped
// epoch, an actor already bound to another role, and an unchanged checkpoint are
// all refused.
#[test]
fn recovery_refuses_foreign_session_epoch_rebound_actor_and_unchanged_checkpoint(
) -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, ActorIdentity, CheckpointIdentity, MemoryRole, ProtocolError,
        RecoveryRequest, SessionIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let request = RecoveryRequest {
        session: state.session(),
        protocol: state.protocol(),
        current_epoch: state.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: state.checkpoint(),
        next_checkpoint: CheckpointIdentity::from_bytes([97; 32]),
        failed_role: MemoryRole::Executor,
        failed_actor: crate::support::actor(MemoryRole::Executor),
        replacement_actor: ActorIdentity::from_bytes([98; 32]),
        replacement_location:
            neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes([99; 32]),
    };
    assert!(plan_recovery(&state, &contract, request).is_ok());

    let mut foreign = request;
    foreign.session = SessionIdentity::from_bytes([1; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, foreign),
        Err(ProtocolError::SessionMismatch)
    );

    let mut skipped = request;
    skipped.next_epoch = crate::support::epoch(3)?;
    assert_eq!(
        plan_recovery(&state, &contract, skipped),
        Err(ProtocolError::EpochMismatch)
    );

    let mut stale_current = request;
    stale_current.current_epoch = crate::support::epoch(3)?;
    assert_eq!(
        plan_recovery(&state, &contract, stale_current),
        Err(ProtocolError::EpochMismatch)
    );

    let mut rebound = request;
    rebound.replacement_actor = crate::support::actor(MemoryRole::Authority);
    assert_eq!(
        plan_recovery(&state, &contract, rebound),
        Err(ProtocolError::ReplacementActorAlreadyBound)
    );

    let mut unchanged = request;
    unchanged.next_checkpoint = unchanged.checkpoint;
    assert_eq!(
        plan_recovery(&state, &contract, unchanged),
        Err(ProtocolError::CheckpointUnchanged)
    );
    Ok(())
}

// Coordination refuses a second role for one actor, an invalid location, a stale
// authority epoch, and delivery without the send/receive capabilities.
#[test]
fn coordination_refuses_rebound_actor_invalid_location_stale_epoch_and_missing_capability(
) -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, plan_delivery, JoinDecision, JoinRequest, LocationIdentity, MemoryRole,
        ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::new_state(&contract)?;
    let requester = JoinRequest {
        actor: crate::support::actor(MemoryRole::Requester),
        role: MemoryRole::Requester,
        location: crate::support::location(MemoryRole::Requester),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let requester_facts = crate::support::authority(
        &state,
        MemoryRole::Requester,
        crate::support::full_capabilities(Vec::new())?,
    );
    let JoinDecision::Joined(joined) = decide_join(&state, &contract, requester, &requester_facts)?
    else {
        unreachable!("the first join must bind the role");
    };

    let mut rebinding = JoinRequest {
        actor: crate::support::actor(MemoryRole::Requester),
        role: MemoryRole::Observer,
        location: crate::support::location(MemoryRole::Requester),
        ..requester
    };
    let mut observer_facts = crate::support::authority(
        &joined,
        MemoryRole::Observer,
        crate::support::full_capabilities(Vec::new())?,
    );
    observer_facts.actor = rebinding.actor;
    observer_facts.location = rebinding.location;
    assert_eq!(
        decide_join(&joined, &contract, rebinding, &observer_facts),
        Err(ProtocolError::ActorAlreadyBound)
    );

    let absent = LocationIdentity::from_bytes([0; 32]);
    rebinding.location = absent;
    rebinding.role = MemoryRole::Observer;
    let mut zero_location = crate::support::authority(
        &state,
        MemoryRole::Observer,
        crate::support::full_capabilities(Vec::new())?,
    );
    zero_location.location = absent;
    zero_location.actor = rebinding.actor;
    assert_eq!(
        decide_join(&state, &contract, rebinding, &zero_location),
        Err(ProtocolError::AuthorityBindingMismatch)
    );

    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let request = crate::support::delivery(&state, route, 70);
    let mut stale =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    stale.epoch = crate::support::epoch(2)?;
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        plan_delivery(&state, &contract, request, &stale, &receiver),
        Err(ProtocolError::AuthorityBindingMismatch)
    );

    let silent = crate::support::authority(
        &state,
        route.from(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        plan_delivery(&state, &contract, request, &silent, &receiver),
        Err(ProtocolError::AuthorityMissing)
    );

    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let mut foreign_protocol = request;
    foreign_protocol.protocol =
        neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes([92; 32]);
    assert_eq!(
        plan_delivery(&state, &contract, foreign_protocol, &sender, &receiver),
        Err(ProtocolError::ProtocolMismatch)
    );
    Ok(())
}

// A join binds a present actor to its role: the absent all-zero actor is
// refused for every declared role, even when the authority facts name it too,
// as recovery refuses an absent replacement actor.
#[test]
fn joining_refuses_the_absent_actor() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, ActorIdentity, JoinDecision, JoinRequest, ParticipantBinding, ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::new_state(&contract)?;
    let absent = ActorIdentity::from_bytes([0; 32]);
    for role in contract.participants().iter().copied() {
        let request = JoinRequest {
            actor: crate::support::actor(role),
            role,
            location: crate::support::location(role),
            session: state.session(),
            protocol: state.protocol(),
            epoch: state.epoch(),
        };
        let facts =
            crate::support::authority(&state, role, crate::support::full_capabilities(Vec::new())?);
        let JoinDecision::Joined(joined) = decide_join(&state, &contract, request, &facts)? else {
            unreachable!("a present actor must bind the free role");
        };
        assert_eq!(
            joined.participants(),
            [ParticipantBinding {
                role,
                actor: request.actor,
                location: request.location,
            }]
        );

        let absent_request = JoinRequest {
            actor: absent,
            ..request
        };
        let mut absent_facts = facts;
        absent_facts.actor = absent;
        assert_eq!(
            decide_join(&state, &contract, absent_request, &absent_facts),
            Err(ProtocolError::InvalidIdentity {
                field: "join-actor"
            })
        );
    }
    Ok(())
}

// An effect observation names its idempotency key, operation and receipt; the
// absent digest is refused for each, so recovery can never report a receipt that
// names nothing.
#[test]
fn effect_observations_require_bound_identities() {
    use neural_stream_memory_ir_core::choreography::{
        IdempotencyIdentity, ObservedEffect, ProtocolError, ReceiptIdentity,
    };

    let idempotency = IdempotencyIdentity::from_bytes([70; 32]);
    let operation = crate::support::operation();
    let receipt = ReceiptIdentity::from_bytes([71; 32]);
    assert!(ObservedEffect::new(idempotency, operation, receipt).is_ok());
    let cases = [
        (
            IdempotencyIdentity::from_bytes([0; 32]),
            operation,
            receipt,
            "effect-idempotency",
        ),
        (
            idempotency,
            neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes([0; 32]),
            receipt,
            "effect-operation",
        ),
        (
            idempotency,
            operation,
            ReceiptIdentity::from_bytes([0; 32]),
            "effect-receipt",
        ),
    ];
    for (key, effect, proof, field) in cases {
        assert!(matches!(
            ObservedEffect::new(key, effect, proof),
            Err(ProtocolError::InvalidIdentity { field: observed }) if observed == field
        ));
    }
}

// A recovery request must name the declared failed actor and a distinct, valid,
// unbound replacement; and an observed effect must match its pending operation.
#[test]
fn recovery_rejects_invalid_replacements() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, ActorIdentity, LocationIdentity, MemoryRole, ProtocolError, RecoveryRequest,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let request = RecoveryRequest {
        session: state.session(),
        protocol: state.protocol(),
        current_epoch: state.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: state.checkpoint(),
        next_checkpoint: neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes(
            [87; 32],
        ),
        failed_role: MemoryRole::Executor,
        failed_actor: crate::support::actor(MemoryRole::Executor),
        replacement_actor: ActorIdentity::from_bytes([88; 32]),
        replacement_location: LocationIdentity::from_bytes([89; 32]),
    };

    let mut unchanged = request;
    unchanged.replacement_actor = request.failed_actor;
    assert_eq!(
        plan_recovery(&state, &contract, unchanged),
        Err(ProtocolError::ReplacementActorUnchanged)
    );

    let mut unbound = request;
    unbound.replacement_actor = ActorIdentity::from_bytes([0; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, unbound),
        Err(ProtocolError::InvalidIdentity {
            field: "replacement-actor"
        })
    );

    let mut placeless = request;
    placeless.replacement_location = LocationIdentity::from_bytes([0; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, placeless),
        Err(ProtocolError::InvalidIdentity {
            field: "replacement-location"
        })
    );

    let mut foreign_protocol = request;
    foreign_protocol.protocol =
        neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes([93; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, foreign_protocol),
        Err(ProtocolError::ProtocolMismatch)
    );

    let mut foreign_checkpoint = request;
    foreign_checkpoint.checkpoint =
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([94; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, foreign_checkpoint),
        Err(ProtocolError::CheckpointMismatch)
    );

    let mut unbound_checkpoint = request;
    unbound_checkpoint.next_checkpoint =
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([0; 32]);
    assert_eq!(
        plan_recovery(&state, &contract, unbound_checkpoint),
        Err(ProtocolError::InvalidIdentity {
            field: "next-checkpoint"
        })
    );

    let mut occupied = request;
    occupied.replacement_actor = crate::support::actor(MemoryRole::Observer);
    assert_eq!(
        plan_recovery(&state, &contract, occupied),
        Err(ProtocolError::ReplacementActorAlreadyBound)
    );

    let mut wrong_actor = request;
    wrong_actor.failed_actor = crate::support::actor(MemoryRole::Requester);
    assert_eq!(
        plan_recovery(&state, &contract, wrong_actor),
        Err(ProtocolError::FailedActorMismatch)
    );
    Ok(())
}

// The protected boundary needs a pending plan, a current runtime seal, and
// authority facts matching the receiver actor, role, location, protocol,
// projection, session and epoch.
#[test]
fn protected_effect_rejects_unpending_plans_and_stale_authority() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_effect, ActorIdentity, LocationIdentity, ProjectionIdentity, ProtocolEpoch,
        ProtocolError, ProtocolIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, plan) = crate::support::deliver(&state, &contract, protected, 82)?;
    let permitted = crate::support::authority(
        &pending,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert!(matches!(
        plan_effect(&pending, plan, &permitted)?,
        neural_stream_memory_ir_core::choreography::EffectDecision::Execute(_)
    ));

    // The same plan checked against a state where it was never delivered, and
    // against the state where it was delivered and then acknowledged.
    assert_eq!(
        plan_effect(&state, plan, &permitted),
        Err(ProtocolError::MessageNotPending)
    );
    let acknowledged = neural_stream_memory_ir_core::choreography::record_acknowledgement(
        &pending,
        plan,
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([83; 32]),
    )?;
    assert_eq!(
        plan_effect(&acknowledged, plan, &permitted),
        Err(ProtocolError::MessageNotPending)
    );

    let mut unsealed = permitted.clone();
    unsealed.runtime_seal =
        neural_stream_memory_ir_core::choreography::RuntimeSealIdentity::from_bytes([0; 32]);
    assert_eq!(
        plan_effect(&pending, plan, &unsealed),
        Err(ProtocolError::RuntimeSealMissing)
    );

    let mut foreign_actor = permitted.clone();
    foreign_actor.actor = ActorIdentity::from_bytes([90; 32]);
    let mut foreign_location = permitted.clone();
    foreign_location.location = LocationIdentity::from_bytes([91; 32]);
    let mut foreign_protocol = permitted.clone();
    foreign_protocol.protocol = ProtocolIdentity::from_bytes([92; 32]);
    let mut foreign_projection = permitted.clone();
    foreign_projection.projection = ProjectionIdentity::from_bytes([93; 32]);
    let mut stale_epoch = permitted.clone();
    stale_epoch.epoch = ProtocolEpoch::new(9)?;
    let mut wrong_role = permitted.clone();
    wrong_role.role = neural_stream_memory_ir_core::choreography::MemoryRole::Requester;
    let mut foreign_session = permitted.clone();
    foreign_session.session =
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([94; 32]);
    for authority in [
        foreign_actor,
        foreign_location,
        foreign_protocol,
        foreign_projection,
        stale_epoch,
        wrong_role,
        foreign_session,
    ] {
        assert_eq!(
            plan_effect(&pending, plan, &authority),
            Err(ProtocolError::AuthorityBindingMismatch)
        );
    }
    Ok(())
}

// A session retains at most 64 messages, pending and acknowledged together; the
// next delivery is refused rather than growing the session without bound.
#[test]
fn a_session_refuses_delivery_past_its_message_bound() -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let mut state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    let bound = 64;
    let mut first = None;
    for seed in 1..=bound {
        let seed =
            u8::try_from(seed).map_err(|_| crate::support::ProtocolError::NoProtectedOperation)?;
        let (next, plan) = crate::support::deliver(&state, &contract, route, seed)?;
        state = next;
        first.get_or_insert(plan);
    }
    assert_eq!(state.pending().len(), bound);
    let refused = |state: &neural_stream_memory_ir_core::choreography::SessionState| {
        neural_stream_memory_ir_core::choreography::plan_delivery(
            state,
            &contract,
            crate::support::delivery(state, route, 200),
            &sender,
            &receiver,
        ) == Err(crate::support::ProtocolError::SessionBoundExceeded)
    };
    assert!(refused(&state));
    // An acknowledged message is still retained, so acknowledging frees no room.
    let acknowledged = neural_stream_memory_ir_core::choreography::record_acknowledgement(
        &state,
        first.ok_or(crate::support::ProtocolError::NoProtectedOperation)?,
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([81; 32]),
    )?;
    assert_eq!(acknowledged.pending().len(), bound - 1);
    assert!(refused(&acknowledged));
    Ok(())
}
// A repeated observation must be exact; a changed receipt for the same
// idempotency is refused.
#[test]
fn repeated_observations_must_be_exact() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        record_effect, ObservedEffect, ProtocolError, ReceiptIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, plan) = crate::support::deliver(&state, &contract, protected, 1)?;
    let observation = ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([101; 32]),
    )?;
    let observed = record_effect(&pending, observation)?;
    assert_eq!(observed.observed_effects().len(), 1);
    assert_eq!(record_effect(&observed, observation)?, observed);

    let changed = ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([102; 32]),
    )?;
    assert_eq!(
        record_effect(&observed, changed),
        Err(ProtocolError::EffectObservationMismatch)
    );
    Ok(())
}

// Replays must match the prior plan exactly, acknowledgements need a pending plan
// and a present receipt, and state/protocol/session bindings are enforced.
#[test]
fn replays_acknowledgements_and_state_bindings_are_exact() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, record_acknowledgement, ProtocolError, ReceiptIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    let (pending, plan) = crate::support::deliver(&state, &contract, route, 80)?;

    // A second route reusing the pending idempotency conflicts with the first plan.
    let other_route = contract
        .routes()
        .iter()
        .copied()
        .find(|candidate| candidate.from() != route.from() || candidate.to() != route.to())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let other_sender = crate::support::authority(
        &state,
        other_route.from(),
        crate::support::sender_capabilities()?,
    );
    let other_receiver = crate::support::authority(
        &state,
        other_route.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert_eq!(
        plan_delivery(
            &pending,
            &contract,
            crate::support::delivery(&pending, other_route, 80),
            &other_sender,
            &other_receiver,
        ),
        Err(ProtocolError::ConflictingReplay)
    );

    assert_eq!(
        record_acknowledgement(&pending, plan, ReceiptIdentity::from_bytes([0; 32])),
        Err(ProtocolError::InvalidIdentity {
            field: "acknowledgement-receipt"
        })
    );
    // A state whose pending plan is a different message must not accept this one.
    let (planning, _other_plan) = crate::support::deliver(&state, &contract, other_route, 84)?;
    assert_eq!(
        record_acknowledgement(&planning, plan, ReceiptIdentity::from_bytes([81; 32])),
        Err(ProtocolError::AcknowledgementMismatch)
    );
    let acknowledged =
        record_acknowledgement(&pending, plan, ReceiptIdentity::from_bytes([81; 32]))?;

    // The same idempotency on another route must not replay the acknowledgement.
    assert_eq!(
        plan_delivery(
            &acknowledged,
            &contract,
            crate::support::delivery(&acknowledged, other_route, 80),
            &other_sender,
            &other_receiver,
        ),
        Err(ProtocolError::ConflictingReplay)
    );

    // The protocol identity must match the state even when the projection does.
    let renaming = neural_stream_memory_ir_core::choreography::ProtocolContract::new(
        crate::support::CriticalProtocol::ToolEffect,
        1,
        neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
            protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes(
                [99; 32],
            ),
            projection: state.projection(),
            messages: [
                neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes(
                    [50; 32],
                ),
                neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes(
                    [51; 32],
                ),
                neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes(
                    [52; 32],
                ),
                neural_stream_memory_ir_core::choreography::MessageTypeIdentity::from_bytes(
                    [53; 32],
                ),
            ],
            protected_operation: crate::support::operation(),
        },
    )?;
    assert_eq!(
        plan_delivery(
            &state,
            &renaming,
            crate::support::delivery(&state, route, 82),
            &sender,
            &receiver,
        ),
        Err(ProtocolError::ProtocolMismatch)
    );

    let mut foreign_session = crate::support::delivery(&state, route, 83);
    foreign_session.session =
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([55; 32]);
    assert_eq!(
        plan_delivery(&state, &contract, foreign_session, &sender, &receiver),
        Err(ProtocolError::SessionMismatch)
    );
    Ok(())
}

// Recovery suppresses a delivery whose effect was observed, but its
// idempotency key stays bound to that effect: reusing the key for a message
// without that protected operation is a conflicting replay, while the exact
// protected re-send is admitted and returns the prior observation.
#[test]
fn a_suppressed_idempotency_key_stays_bound_to_its_effect() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, plan_effect, plan_recovery, record_effect, ActorIdentity,
        CheckpointIdentity, EffectDecision, LocationIdentity, MemoryRole, ObservedEffect,
        ProtocolError, ReceiptIdentity, RecoveryRequest, SuppressedReplay,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(ProtocolError::NoProtectedOperation)?;
    let ordinary = contract.routes()[0];
    assert_eq!(ordinary.protected_operation(), None);
    let (pending, plan) = crate::support::deliver(&state, &contract, protected, 85)?;
    let observed = ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([86; 32]),
    )?;
    let pending = record_effect(&pending, observed)?;
    let recovery = plan_recovery(
        &pending,
        &contract,
        RecoveryRequest {
            session: pending.session(),
            protocol: pending.protocol(),
            current_epoch: pending.epoch(),
            next_epoch: crate::support::epoch(2)?,
            checkpoint: pending.checkpoint(),
            next_checkpoint: CheckpointIdentity::from_bytes([87; 32]),
            failed_role: MemoryRole::Observer,
            failed_actor: crate::support::actor(MemoryRole::Observer),
            replacement_actor: ActorIdentity::from_bytes([88; 32]),
            replacement_location: LocationIdentity::from_bytes([89; 32]),
        },
    )?;
    assert_eq!(
        recovery.suppressed(),
        [SuppressedReplay {
            idempotency: plan.idempotency(),
            receipt: observed.receipt(),
        }]
    );
    let recovered = recovery.state();
    assert!(recovered.pending().is_empty());

    // The unprotected route with a fresh key is delivered; with the suppressed
    // key it conflicts with the observed effect.
    let (_, fresh) = crate::support::deliver(recovered, &contract, ordinary, 90)?;
    assert_eq!(fresh.protected_operation(), None);
    let sender = crate::support::authority(
        recovered,
        ordinary.from(),
        crate::support::sender_capabilities()?,
    );
    let receiver = crate::support::authority(
        recovered,
        ordinary.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        plan_delivery(
            recovered,
            &contract,
            crate::support::delivery(recovered, ordinary, 85),
            &sender,
            &receiver,
        ),
        Err(ProtocolError::ConflictingReplay)
    );

    // The exact protected re-send is admitted and repeats no effect.
    let (resent_state, resent) = crate::support::deliver(recovered, &contract, protected, 85)?;
    assert_eq!(resent.idempotency(), plan.idempotency());
    assert_eq!(
        resent.protected_operation(),
        Some(crate::support::operation())
    );
    let executor = crate::support::authority(
        &resent_state,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert_eq!(
        plan_effect(&resent_state, resent, &executor),
        Ok(EffectDecision::PriorObservation(observed))
    );
    Ok(())
}

// Delivery binds the declared participants and current sender/receiver authority.
#[test]
fn delivery_rejects_foreign_actors_and_stale_authority() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, ActorIdentity, CapabilityDraft, CapabilityFacts, MemoryRole,
        ProjectionIdentity, ProtocolError, ProtocolIdentity, RuntimeSealIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert!(plan_delivery(
        &state,
        &contract,
        crate::support::delivery(&state, route, 70),
        &sender,
        &receiver,
    )
    .is_ok());

    let mut wrong_sender = crate::support::delivery(&state, route, 71);
    wrong_sender.sender_actor = ActorIdentity::from_bytes([95; 32]);
    assert_eq!(
        plan_delivery(&state, &contract, wrong_sender, &sender, &receiver),
        Err(ProtocolError::SenderBindingMismatch)
    );
    let mut wrong_receiver = crate::support::delivery(&state, route, 72);
    wrong_receiver.receiver_actor = ActorIdentity::from_bytes([96; 32]);
    assert_eq!(
        plan_delivery(&state, &contract, wrong_receiver, &sender, &receiver),
        Err(ProtocolError::ReceiverBindingMismatch)
    );

    let deaf = crate::support::authority(
        &state,
        route.to(),
        CapabilityFacts::new(CapabilityDraft {
            can_join: false,
            can_send: false,
            can_receive: false,
            operations: vec![crate::support::operation()],
        })?,
    );
    assert_eq!(
        plan_delivery(
            &state,
            &contract,
            crate::support::delivery(&state, route, 73),
            &sender,
            &deaf,
        ),
        Err(ProtocolError::AuthorityMissing)
    );

    let mut unsealed = sender.clone();
    unsealed.runtime_seal = RuntimeSealIdentity::from_bytes([0; 32]);
    let mut foreign_actor = sender.clone();
    foreign_actor.actor = ActorIdentity::from_bytes([97; 32]);
    let mut wrong_role = sender.clone();
    wrong_role.role = MemoryRole::Observer;
    let mut foreign_protocol = sender.clone();
    foreign_protocol.protocol = ProtocolIdentity::from_bytes([98; 32]);
    let mut foreign_projection = sender.clone();
    foreign_projection.projection = ProjectionIdentity::from_bytes([99; 32]);
    let mut foreign_session = sender.clone();
    foreign_session.session =
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([55; 32]);
    assert_eq!(
        plan_delivery(
            &state,
            &contract,
            crate::support::delivery(&state, route, 74),
            &unsealed,
            &receiver,
        ),
        Err(ProtocolError::RuntimeSealMissing)
    );
    for stale in [
        foreign_actor,
        wrong_role,
        foreign_protocol,
        foreign_projection,
        foreign_session,
    ] {
        assert_eq!(
            plan_delivery(
                &state,
                &contract,
                crate::support::delivery(&state, route, 75),
                &stale,
                &receiver,
            ),
            Err(ProtocolError::AuthorityBindingMismatch)
        );
    }
    Ok(())
}

// Only the protected route carries an operation; any other pending plan cannot be
// planned as an effect.
#[test]
fn planning_an_effect_on_an_unprotected_route_is_refused() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{plan_effect, ProtocolError};

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_none())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, plan) = crate::support::deliver(&state, &contract, route, 70)?;
    let receiver = crate::support::authority(
        &pending,
        route.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert_eq!(
        plan_effect(&pending, plan, &receiver),
        Err(ProtocolError::NoProtectedOperation)
    );
    Ok(())
}

// An effect observation must name the pending message's protected operation, and a
// delivery needs a present idempotency identity.
#[test]
fn effect_operations_and_delivery_idempotency_are_exact() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, record_effect, DeliveryRequest, IdempotencyIdentity, ObservedEffect,
        OperationIdentity, ProtocolError, ReceiptIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (pending, plan) = crate::support::deliver(&state, &contract, route, 1)?;

    let other = ObservedEffect::new(
        plan.idempotency(),
        OperationIdentity::from_bytes([77; 32]),
        ReceiptIdentity::from_bytes([103; 32]),
    )?;
    assert_eq!(
        record_effect(&pending, other),
        Err(ProtocolError::EffectObservationMismatch)
    );

    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    let mut unbound = crate::support::delivery(&state, route, 2);
    unbound.idempotency = IdempotencyIdentity::from_bytes([0; 32]);
    let DeliveryRequest { .. } = unbound;
    assert_eq!(
        plan_delivery(&state, &contract, unbound, &sender, &receiver),
        Err(ProtocolError::InvalidIdentity {
            field: "delivery-idempotency"
        })
    );
    Ok(())
}

// Joining roles in reverse order preserves their exact sorted participant bindings.
#[test]
fn joined_participants_are_sorted_by_role() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, JoinDecision, JoinRequest, MemoryRole,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let mut state = crate::support::new_state(&contract)?;
    for role in [MemoryRole::Requester, MemoryRole::Authority] {
        let request = JoinRequest {
            actor: crate::support::actor(role),
            role,
            location: crate::support::location(role),
            session: state.session(),
            protocol: state.protocol(),
            epoch: state.epoch(),
        };
        let authority =
            crate::support::authority(&state, role, crate::support::full_capabilities(Vec::new())?);
        state = match decide_join(&state, &contract, request, &authority)? {
            JoinDecision::Joined(next) => next,
            JoinDecision::Existing(_) => unreachable!("each role is joined once"),
        };
    }
    assert_eq!(
        state.participants(),
        [
            neural_stream_memory_ir_core::choreography::ParticipantBinding {
                role: MemoryRole::Authority,
                actor: crate::support::actor(MemoryRole::Authority),
                location: crate::support::location(MemoryRole::Authority),
            },
            neural_stream_memory_ir_core::choreography::ParticipantBinding {
                role: MemoryRole::Requester,
                actor: crate::support::actor(MemoryRole::Requester),
                location: crate::support::location(MemoryRole::Requester),
            },
        ]
    );
    Ok(())
}

// New deliveries are returned in plan order even when requests arrive backward.
#[test]
fn pending_deliveries_are_sorted_by_idempotency() -> crate::support::TestResult {
    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let (state, _) = crate::support::deliver(&state, &contract, route, 91)?;
    let (state, _) = crate::support::deliver(&state, &contract, route, 90)?;
    assert_eq!(
        state
            .pending()
            .iter()
            .map(|plan| plan.idempotency().bytes()[0])
            .collect::<Vec<_>>(),
        vec![90, 91]
    );
    Ok(())
}

// Acknowledgement insertion order cannot change the resulting session state.
#[test]
fn acknowledged_state_is_independent_of_acknowledgement_order() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{record_acknowledgement, ReceiptIdentity};

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let initial = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let (pending, first) = crate::support::deliver(&initial, &contract, route, 71)?;
    let (pending, second) = crate::support::deliver(&pending, &contract, route, 72)?;
    let first_receipt = ReceiptIdentity::from_bytes([73; 32]);
    let second_receipt = ReceiptIdentity::from_bytes([74; 32]);

    let first_then_second = record_acknowledgement(
        &record_acknowledgement(&pending, first, first_receipt)?,
        second,
        second_receipt,
    )?;
    let second_then_first = record_acknowledgement(
        &record_acknowledgement(&pending, second, second_receipt)?,
        first,
        first_receipt,
    )?;
    assert_eq!(first_then_second, second_then_first);
    Ok(())
}

// A valid observation without its pending delivery reports the observation mismatch.
#[test]
fn recording_an_unbound_effect_reports_observation_mismatch() {
    use neural_stream_memory_ir_core::choreography::{
        record_effect, IdempotencyIdentity, ObservedEffect, ProtocolError, ReceiptIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect).unwrap();
    let state = crate::support::new_state(&contract).unwrap();
    let observation = ObservedEffect::new(
        IdempotencyIdentity::from_bytes([75; 32]),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([76; 32]),
    )
    .unwrap();
    assert_eq!(
        record_effect(&state, observation),
        Err(ProtocolError::EffectObservationMismatch)
    );
}

// Distinct observations remain sorted when recorded in reverse identity order.
#[test]
fn observed_effects_are_sorted_by_idempotency() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        record_effect, ObservedEffect, ReceiptIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let mut state = crate::support::joined_state(&contract)?;
    let route = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(crate::support::ProtocolError::NoProtectedOperation)?;
    let (next, plan_90) = crate::support::deliver(&state, &contract, route, 90)?;
    state = next;
    let (next, plan_80) = crate::support::deliver(&state, &contract, route, 80)?;
    state = next;
    let observation_90 = ObservedEffect::new(
        plan_90.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([92; 32]),
    )?;
    let observation_80 = ObservedEffect::new(
        plan_80.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([81; 32]),
    )?;
    state = record_effect(&state, observation_90)?;
    state = record_effect(&state, observation_80)?;
    assert_eq!(state.observed_effects(), [observation_80, observation_90]);
    Ok(())
}

// A valid state from another contract reports ProtocolMismatch before routing.
#[test]
fn delivery_rejects_a_state_from_another_protocol() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{plan_delivery, ProtocolError};

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let foreign_contract =
        crate::support::contract(crate::support::CriticalProtocol::CandidatePromotion)?;
    let foreign_state = crate::support::joined_state(&foreign_contract)?;
    let route = contract.routes()[0];
    let request = crate::support::delivery(&foreign_state, route, 77);
    let sender = crate::support::authority(
        &foreign_state,
        route.from(),
        crate::support::sender_capabilities()?,
    );
    let receiver = crate::support::authority(
        &foreign_state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        plan_delivery(&foreign_state, &contract, request, &sender, &receiver),
        Err(ProtocolError::ProtocolMismatch)
    );
    Ok(())
}

// A state that shares the protocol identity but was projected from another
// contract is a protocol mismatch too.
#[test]
fn delivery_rejects_a_state_from_another_projection() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, ProjectionIdentity, ProtocolBindingDraft, ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let reprojected = crate::support::ProtocolContract::new(
        crate::support::CriticalProtocol::ToolEffect,
        1,
        ProtocolBindingDraft {
            protocol: contract.identity(),
            projection: ProjectionIdentity::from_bytes([99; 32]),
            messages: [
                crate::support::MessageTypeIdentity::from_bytes([50; 32]),
                crate::support::MessageTypeIdentity::from_bytes([51; 32]),
                crate::support::MessageTypeIdentity::from_bytes([52; 32]),
                crate::support::MessageTypeIdentity::from_bytes([53; 32]),
            ],
            protected_operation: crate::support::operation(),
        },
    )?;
    assert_eq!(reprojected.identity(), contract.identity());
    assert_ne!(reprojected.projection(), contract.projection());
    let state = crate::support::joined_state(&reprojected)?;
    let route = contract.routes()[0];
    let request = crate::support::delivery(&state, route, 77);
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    assert_eq!(
        plan_delivery(&state, &contract, request, &sender, &receiver),
        Err(ProtocolError::ProtocolMismatch)
    );
    Ok(())
}

// The maximum epoch cannot advance and reports the dedicated overflow error.
#[test]
fn epoch_successor_reports_overflow() {
    use neural_stream_memory_ir_core::choreography::{ProtocolEpoch, ProtocolError};

    assert_eq!(
        ProtocolEpoch::new(u64::MAX).unwrap().successor(),
        Err(ProtocolError::EpochOverflow)
    );
}

// Recovery returns the exact checkpoint, epoch, participant, pending, and replay state.
#[test]
fn recovery_returns_rebased_state_and_replays_with_replacement_actor() -> crate::support::TestResult
{
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, plan_recovery, DeliveryDecision, MemoryRole, RecoveryRequest,
    };

    let contract =
        crate::support::contract(crate::support::CriticalProtocol::EvidenceInvalidation)?;
    let state = crate::support::joined_state(&contract)?;
    let outgoing = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.from() == MemoryRole::Compiler && route.to() == MemoryRole::Detector)
        .ok_or(crate::support::ProtocolError::RouteNotDeclared)?;
    let incoming = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.from() == MemoryRole::Authority && route.to() == MemoryRole::Compiler)
        .ok_or(crate::support::ProtocolError::RouteNotDeclared)?;
    let (state, _) = crate::support::deliver(&state, &contract, outgoing, 90)?;
    let (state, _) = crate::support::deliver(&state, &contract, incoming, 80)?;
    let replacement_actor =
        neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([200; 32]);
    let replacement_location =
        neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes([201; 32]);
    let next_checkpoint =
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([202; 32]);
    let next_epoch = crate::support::epoch(2)?;
    let request = RecoveryRequest {
        session: state.session(),
        protocol: state.protocol(),
        current_epoch: state.epoch(),
        next_epoch,
        checkpoint: state.checkpoint(),
        next_checkpoint,
        failed_role: MemoryRole::Compiler,
        failed_actor: crate::support::actor(MemoryRole::Compiler),
        replacement_actor,
        replacement_location,
    };
    let recovery = plan_recovery(&state, &contract, request)?;
    assert_eq!(recovery.state().epoch(), next_epoch);
    assert_eq!(recovery.state().checkpoint(), next_checkpoint);
    assert_eq!(
        recovery
            .state()
            .participants()
            .iter()
            .find(|binding| binding.role == MemoryRole::Compiler)
            .map(|binding| (binding.actor, binding.location)),
        Some((replacement_actor, replacement_location))
    );
    assert_eq!(recovery.state().pending(), recovery.replay());
    let replay_ids = recovery
        .replay()
        .iter()
        .map(|plan| plan.idempotency().bytes()[0])
        .collect::<Vec<_>>();
    assert_eq!(replay_ids, vec![80, 90]);
    assert!(recovery
        .replay()
        .iter()
        .all(|plan| plan.epoch() == next_epoch));

    for (route, seed, sender_is_replaced, receiver_is_replaced) in
        [(outgoing, 90, true, false), (incoming, 80, false, true)]
    {
        let mut delivery = crate::support::delivery(recovery.state(), route, seed);
        let mut sender = crate::support::authority(
            recovery.state(),
            route.from(),
            crate::support::sender_capabilities()?,
        );
        let mut receiver = crate::support::authority(
            recovery.state(),
            route.to(),
            crate::support::receiver_capabilities(vec![crate::support::operation()])?,
        );
        if sender_is_replaced {
            delivery.sender_actor = replacement_actor;
            sender.actor = replacement_actor;
            sender.location = replacement_location;
        }
        if receiver_is_replaced {
            delivery.receiver_actor = replacement_actor;
            receiver.actor = replacement_actor;
            receiver.location = replacement_location;
        }
        let expected = recovery
            .replay()
            .iter()
            .copied()
            .find(|plan| plan.idempotency().bytes()[0] == seed)
            .ok_or(crate::support::ProtocolError::ConflictingReplay)?;
        assert_eq!(
            plan_delivery(recovery.state(), &contract, delivery, &sender, &receiver,),
            Ok(DeliveryDecision::PendingReplay(expected))
        );
    }
    Ok(())
}

// Recovery rejects an undeclared failed role with RoleNotDeclared.
#[test]
fn recovery_rejects_an_undeclared_failed_role() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, ActorIdentity, LocationIdentity, MemoryRole, ProtocolError, RecoveryRequest,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let request = RecoveryRequest {
        session: state.session(),
        protocol: state.protocol(),
        current_epoch: state.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: state.checkpoint(),
        next_checkpoint: neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes(
            [203; 32],
        ),
        failed_role: MemoryRole::Compiler,
        failed_actor: crate::support::actor(MemoryRole::Compiler),
        replacement_actor: ActorIdentity::from_bytes([204; 32]),
        replacement_location: LocationIdentity::from_bytes([205; 32]),
    };
    assert_eq!(
        plan_recovery(&state, &contract, request),
        Err(ProtocolError::RoleNotDeclared)
    );
    Ok(())
}

// Recovery replaces the actor that holds a failed role. For every role, one
// the contract never declared is RoleNotDeclared, and a declared role nobody
// holds yet is RoleNotBound, where the same request recovers once it is held.
#[test]
fn recovery_needs_a_declared_and_bound_failed_role() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, ActorIdentity, CheckpointIdentity, LocationIdentity, MemoryRole,
        ProtocolError, RecoveryRequest,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let joined = crate::support::joined_state(&contract)?;
    let request = |state: &crate::support::SessionState, role: MemoryRole| {
        Ok::<_, ProtocolError>(RecoveryRequest {
            session: state.session(),
            protocol: state.protocol(),
            current_epoch: state.epoch(),
            next_epoch: crate::support::epoch(2)?,
            checkpoint: state.checkpoint(),
            next_checkpoint: CheckpointIdentity::from_bytes([203; 32]),
            failed_role: role,
            failed_actor: crate::support::actor(role),
            replacement_actor: ActorIdentity::from_bytes([204; 32]),
            replacement_location: LocationIdentity::from_bytes([205; 32]),
        })
    };
    let roles = [
        MemoryRole::Compiler,
        MemoryRole::Authority,
        MemoryRole::Repository,
        MemoryRole::Publisher,
        MemoryRole::Requester,
        MemoryRole::Executor,
        MemoryRole::Observer,
        MemoryRole::Proposer,
        MemoryRole::Evaluator,
        MemoryRole::Promoter,
        MemoryRole::Detector,
    ];
    for role in roles {
        if contract.participants().contains(&role) {
            let recovered = plan_recovery(&joined, &contract, request(&joined, role)?)?;
            assert_eq!(recovered.state().epoch(), crate::support::epoch(2)?);
            let vacant = joined_except(&contract, role)?;
            assert_eq!(
                plan_recovery(&vacant, &contract, request(&vacant, role)?),
                Err(ProtocolError::RoleNotBound)
            );
        } else {
            assert_eq!(
                plan_recovery(&joined, &contract, request(&joined, role)?),
                Err(ProtocolError::RoleNotDeclared)
            );
        }
    }
    Ok(())
}

// A session where every declared role except `vacant` has joined.
fn joined_except(
    contract: &crate::support::ProtocolContract,
    vacant: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> Result<crate::support::SessionState, crate::support::ProtocolError> {
    use neural_stream_memory_ir_core::choreography::{decide_join, JoinDecision, JoinRequest};

    let mut state = crate::support::new_state(contract)?;
    for role in contract.participants().iter().copied() {
        if role == vacant {
            continue;
        }
        let facts =
            crate::support::authority(&state, role, crate::support::full_capabilities(Vec::new())?);
        let request = JoinRequest {
            actor: crate::support::actor(role),
            role,
            location: crate::support::location(role),
            session: state.session(),
            protocol: state.protocol(),
            epoch: state.epoch(),
        };
        state = match decide_join(&state, contract, request, &facts)? {
            JoinDecision::Joined(next) | JoinDecision::Existing(next) => next,
        };
    }
    assert_eq!(
        state.participants().len() + 1,
        contract.participants().len()
    );
    Ok(state)
}

// Recovery clears retained pending plans but preserves the effect-observation bound.
#[test]
fn recovery_reclaims_pending_slots_without_resetting_observation_bound(
) -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, record_effect, ActorIdentity, CheckpointIdentity, LocationIdentity,
        MemoryRole, ObservedEffect, ProtocolError, ReceiptIdentity, RecoveryRequest,
        MAX_SESSION_MESSAGES,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let mut state = crate::support::joined_state(&contract)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(ProtocolError::NoProtectedOperation)?;

    for index in 0..MAX_SESSION_MESSAGES {
        let seed = (index + 1) as u8;
        let (pending, plan) = crate::support::deliver(&state, &contract, protected, seed)?;
        let observation = ObservedEffect::new(
            plan.idempotency(),
            crate::support::operation(),
            ReceiptIdentity::from_bytes([seed + 100; 32]),
        )?;
        state = record_effect(&pending, observation)?;
        assert_eq!(state.observed_effects().len(), index + 1);
        if index + 1 == MAX_SESSION_MESSAGES {
            assert_eq!(state.observed_effects().len(), MAX_SESSION_MESSAGES);
        }

        let failed_actor = state
            .participants()
            .iter()
            .find(|binding| binding.role == MemoryRole::Requester)
            .map(|binding| binding.actor)
            .ok_or(ProtocolError::RoleNotDeclared)?;
        let next_checkpoint = CheckpointIdentity::from_bytes([(70 + index as u8); 32]);
        let recovery = plan_recovery(
            &state,
            &contract,
            RecoveryRequest {
                session: state.session(),
                protocol: state.protocol(),
                current_epoch: state.epoch(),
                next_epoch: state.epoch().successor()?,
                checkpoint: state.checkpoint(),
                next_checkpoint,
                failed_role: MemoryRole::Requester,
                failed_actor,
                replacement_actor: ActorIdentity::from_bytes([(120 + index as u8); 32]),
                replacement_location: LocationIdentity::from_bytes([(180 + index as u8); 32]),
            },
        )?;
        assert_eq!(recovery.suppressed().len(), 1);
        state = recovery.state().clone();
        assert!(state.pending().is_empty());
        assert_eq!(state.observed_effects().len(), index + 1);
    }

    let (pending, plan) = crate::support::deliver(
        &state,
        &contract,
        protected,
        (MAX_SESSION_MESSAGES as u8) + 1,
    )?;
    let observation = ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([250; 32]),
    )?;
    assert_eq!(
        record_effect(&pending, observation),
        Err(ProtocolError::SessionBoundExceeded)
    );
    Ok(())
}

// The protected boundary never authorizes an effect the session could not
// record: once MAX_SESSION_MESSAGES effects are observed, a new protected
// effect is refused, as its observation would be, while an effect already
// observed still returns its prior observation.
#[test]
fn a_session_refuses_new_effects_past_its_observation_bound() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_effect, record_effect, EffectDecision, EffectPlan, ObservedEffect, ProtocolError,
        ReceiptIdentity, MAX_SESSION_MESSAGES,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(ProtocolError::NoProtectedOperation)?;

    // One below the bound the new effect executes; once it is recorded the
    // session is full and the same plan returns the prior observation.
    let below = observed_session(&contract, MAX_SESSION_MESSAGES - 1)?;
    let (pending, plan) = crate::support::deliver(&below, &contract, protected, 250)?;
    let executor = crate::support::authority(
        &pending,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert_eq!(
        plan_effect(&pending, plan, &executor),
        Ok(EffectDecision::Execute(EffectPlan {
            message: plan,
            operation: crate::support::operation(),
        }))
    );
    let observation = ObservedEffect::new(
        plan.idempotency(),
        crate::support::operation(),
        ReceiptIdentity::from_bytes([251; 32]),
    )?;
    let full = record_effect(&pending, observation)?;
    assert_eq!(full.observed_effects().len(), MAX_SESSION_MESSAGES);
    assert_eq!(
        plan_effect(&full, plan, &executor),
        Ok(EffectDecision::PriorObservation(observation))
    );

    // At the bound the same new effect is refused before it can execute.
    let at_bound = observed_session(&contract, MAX_SESSION_MESSAGES)?;
    let (pending, plan) = crate::support::deliver(&at_bound, &contract, protected, 250)?;
    let executor = crate::support::authority(
        &pending,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    assert_eq!(
        plan_effect(&pending, plan, &executor),
        Err(ProtocolError::SessionBoundExceeded)
    );
    assert_eq!(
        record_effect(&pending, observation),
        Err(ProtocolError::SessionBoundExceeded)
    );
    Ok(())
}

// A joined ToolEffect session whose `count` protected effects were observed,
// then suppressed by one recovery, so none of them is still pending.
fn observed_session(
    contract: &crate::support::ProtocolContract,
    count: usize,
) -> Result<crate::support::SessionState, crate::support::ProtocolError> {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, record_effect, ActorIdentity, CheckpointIdentity, LocationIdentity,
        MemoryRole, ObservedEffect, ProtocolError, ReceiptIdentity, RecoveryRequest,
    };

    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(ProtocolError::NoProtectedOperation)?;
    let mut state = crate::support::joined_state(contract)?;
    for seed in 1..=count {
        let seed = u8::try_from(seed).map_err(|_| ProtocolError::SessionBoundExceeded)?;
        let (pending, plan) = crate::support::deliver(&state, contract, protected, seed)?;
        let observation = ObservedEffect::new(
            plan.idempotency(),
            crate::support::operation(),
            ReceiptIdentity::from_bytes([seed; 32]),
        )?;
        state = record_effect(&pending, observation)?;
    }
    let recovery = plan_recovery(
        &state,
        contract,
        RecoveryRequest {
            session: state.session(),
            protocol: state.protocol(),
            current_epoch: state.epoch(),
            next_epoch: state.epoch().successor()?,
            checkpoint: state.checkpoint(),
            next_checkpoint: CheckpointIdentity::from_bytes([249; 32]),
            failed_role: MemoryRole::Requester,
            failed_actor: crate::support::actor(MemoryRole::Requester),
            replacement_actor: ActorIdentity::from_bytes([248; 32]),
            replacement_location: LocationIdentity::from_bytes([247; 32]),
        },
    )?;
    assert_eq!(recovery.suppressed().len(), count);
    assert!(recovery.state().pending().is_empty());
    assert_eq!(recovery.state().observed_effects().len(), count);
    Ok(recovery.state().clone())
}

fn foreign_protocol_contract(
    state: &crate::support::SessionState,
) -> Result<crate::support::ProtocolContract, crate::support::ProtocolError> {
    neural_stream_memory_ir_core::choreography::ProtocolContract::new(
        crate::support::CriticalProtocol::ToolEffect,
        1,
        neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
            protocol: neural_stream_memory_ir_core::choreography::ProtocolIdentity::from_bytes(
                [99; 32],
            ),
            projection: state.projection(),
            messages: [
                crate::support::MessageTypeIdentity::from_bytes([50; 32]),
                crate::support::MessageTypeIdentity::from_bytes([51; 32]),
                crate::support::MessageTypeIdentity::from_bytes([52; 32]),
                crate::support::MessageTypeIdentity::from_bytes([53; 32]),
            ],
            protected_operation: crate::support::operation(),
        },
    )
}

// A join must reject a contract whose identity does not bind the current state.
#[test]
fn joining_rejects_a_foreign_contract_identity() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{decide_join, JoinRequest, MemoryRole};

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::new_state(&contract)?;
    let foreign = foreign_protocol_contract(&state)?;
    let request = JoinRequest {
        actor: crate::support::actor(MemoryRole::Requester),
        role: MemoryRole::Requester,
        location: crate::support::location(MemoryRole::Requester),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let authority = crate::support::authority(
        &state,
        MemoryRole::Requester,
        crate::support::full_capabilities(Vec::new())?,
    );
    assert_eq!(
        decide_join(&state, &foreign, request, &authority),
        Err(crate::support::ProtocolError::ProtocolMismatch)
    );
    Ok(())
}

// A join request must match the current session binding before authority checks.
#[test]
fn joining_rejects_a_foreign_session_identity() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, JoinRequest, MemoryRole, SessionIdentity,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::new_state(&contract)?;
    let request = JoinRequest {
        actor: crate::support::actor(MemoryRole::Requester),
        role: MemoryRole::Requester,
        location: crate::support::location(MemoryRole::Requester),
        session: SessionIdentity::from_bytes([98; 32]),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let authority = crate::support::authority(
        &state,
        MemoryRole::Requester,
        crate::support::full_capabilities(Vec::new())?,
    );
    assert_eq!(
        decide_join(&state, &contract, request, &authority),
        Err(crate::support::ProtocolError::SessionMismatch)
    );
    Ok(())
}

// Delivery rejects a receiver authority bound to a different location.
#[test]
fn delivery_rejects_a_receiver_location_mismatch() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_delivery, LocationIdentity, ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let route = contract.routes()[0];
    let request = crate::support::delivery(&state, route, 101);
    let sender =
        crate::support::authority(&state, route.from(), crate::support::sender_capabilities()?);
    let mut receiver = crate::support::authority(
        &state,
        route.to(),
        crate::support::receiver_capabilities(Vec::new())?,
    );
    receiver.location = LocationIdentity::from_bytes([98; 32]);
    assert_eq!(
        plan_delivery(&state, &contract, request, &sender, &receiver),
        Err(ProtocolError::AuthorityBindingMismatch)
    );
    Ok(())
}

// Recovery rejects a contract identity that does not bind the current state.
#[test]
fn recovery_rejects_a_foreign_contract_identity() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        plan_recovery, ActorIdentity, CheckpointIdentity, LocationIdentity, MemoryRole,
        RecoveryRequest,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let foreign = foreign_protocol_contract(&state)?;
    let request = RecoveryRequest {
        session: state.session(),
        protocol: state.protocol(),
        current_epoch: state.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: state.checkpoint(),
        next_checkpoint: CheckpointIdentity::from_bytes([97; 32]),
        failed_role: MemoryRole::Executor,
        failed_actor: crate::support::actor(MemoryRole::Executor),
        replacement_actor: ActorIdentity::from_bytes([98; 32]),
        replacement_location: LocationIdentity::from_bytes([99; 32]),
    };
    assert_eq!(
        plan_recovery(&state, &foreign, request),
        Err(crate::support::ProtocolError::ProtocolMismatch)
    );
    Ok(())
}

// A contract that reuses the session's protocol and projection identities but
// may differ in kind, version, message types or protected operation.
fn contract_reusing_identities(
    state: &crate::support::SessionState,
    kind: crate::support::CriticalProtocol,
    version: u16,
    messages: [u8; 4],
    operation: crate::support::OperationIdentity,
) -> Result<crate::support::ProtocolContract, crate::support::ProtocolError> {
    crate::support::ProtocolContract::new(
        kind,
        version,
        neural_stream_memory_ir_core::choreography::ProtocolBindingDraft {
            protocol: state.protocol(),
            projection: state.projection(),
            messages: messages
                .map(|seed| crate::support::MessageTypeIdentity::from_bytes([seed; 32])),
            protected_operation: operation,
        },
    )
}

// A full session never takes a role its own contract did not declare: a join
// under another protocol kind's contract that reuses the session's identities
// is a protocol mismatch, so the session keeps at most its contract's roles.
#[test]
fn a_full_session_refuses_a_role_from_another_protocol_kind() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, JoinRequest, MemoryRole, ProtocolError,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let state = crate::support::joined_state(&contract)?;
    let publication = contract_reusing_identities(
        &state,
        crate::support::CriticalProtocol::MemoryPublication,
        1,
        [50, 51, 52, 53],
        crate::support::operation(),
    )?;
    assert!(publication.participants().contains(&MemoryRole::Compiler));
    let role = MemoryRole::Compiler;
    let request = JoinRequest {
        actor: crate::support::actor(role),
        role,
        location: crate::support::location(role),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
    };
    let facts =
        crate::support::authority(&state, role, crate::support::full_capabilities(Vec::new())?);
    assert_eq!(
        decide_join(&state, &contract, request, &facts),
        Err(ProtocolError::RoleNotDeclared)
    );
    assert_eq!(
        decide_join(&state, &publication, request, &facts),
        Err(ProtocolError::ProtocolMismatch)
    );
    assert_eq!(state.participants().len(), contract.participants().len());
    Ok(())
}

// A session is bound to the whole contract that created it. A contract that
// reuses its protocol and projection identities with another protocol kind,
// version, protected operation or message type is a protocol mismatch for a
// join, a delivery and a recovery alike.
#[test]
fn a_session_refuses_a_contract_that_reuses_its_identities() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::choreography::{
        decide_join, plan_delivery, plan_recovery, ActorIdentity, CheckpointIdentity,
        DeliveryDecision, JoinDecision, JoinRequest, LocationIdentity, MemoryRole,
        OperationIdentity, ProtocolError, RecoveryRequest,
    };

    let contract = crate::support::contract(crate::support::CriticalProtocol::ToolEffect)?;
    let fresh = crate::support::new_state(&contract)?;
    let joined = crate::support::joined_state(&contract)?;

    let role = MemoryRole::Authority;
    let join = JoinRequest {
        actor: crate::support::actor(role),
        role,
        location: crate::support::location(role),
        session: fresh.session(),
        protocol: fresh.protocol(),
        epoch: fresh.epoch(),
    };
    let join_facts =
        crate::support::authority(&fresh, role, crate::support::full_capabilities(Vec::new())?);
    let protected = contract
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or(ProtocolError::NoProtectedOperation)?;
    let delivery = crate::support::delivery(&joined, protected, 90);
    let sender = crate::support::authority(
        &joined,
        protected.from(),
        crate::support::sender_capabilities()?,
    );
    let receiver = crate::support::authority(
        &joined,
        protected.to(),
        crate::support::receiver_capabilities(vec![crate::support::operation()])?,
    );
    let recovery = RecoveryRequest {
        session: joined.session(),
        protocol: joined.protocol(),
        current_epoch: joined.epoch(),
        next_epoch: crate::support::epoch(2)?,
        checkpoint: joined.checkpoint(),
        next_checkpoint: CheckpointIdentity::from_bytes([97; 32]),
        failed_role: MemoryRole::Executor,
        failed_actor: crate::support::actor(MemoryRole::Executor),
        replacement_actor: ActorIdentity::from_bytes([98; 32]),
        replacement_location: LocationIdentity::from_bytes([99; 32]),
    };

    // The session's own contract: the join binds, the protected delivery
    // carries its operation, and the recovery advances the epoch.
    let JoinDecision::Joined(bound) = decide_join(&fresh, &contract, join, &join_facts)? else {
        unreachable!("the free role must bind");
    };
    assert_eq!(bound.participants().len(), 1);
    let DeliveryDecision::Deliver { plan, .. } =
        plan_delivery(&joined, &contract, delivery, &sender, &receiver)?
    else {
        unreachable!("a new delivery must be planned");
    };
    assert_eq!(
        plan.protected_operation(),
        Some(crate::support::operation())
    );
    assert_eq!(
        plan_recovery(&joined, &contract, recovery)?.state().epoch(),
        crate::support::epoch(2)?
    );

    let operation = crate::support::operation();
    let reused = [
        contract_reusing_identities(
            &joined,
            crate::support::CriticalProtocol::MemoryPublication,
            1,
            [50, 51, 52, 53],
            operation,
        )?,
        contract_reusing_identities(
            &joined,
            crate::support::CriticalProtocol::ToolEffect,
            2,
            [50, 51, 52, 53],
            operation,
        )?,
        contract_reusing_identities(
            &joined,
            crate::support::CriticalProtocol::ToolEffect,
            1,
            [50, 51, 52, 53],
            OperationIdentity::from_bytes([41; 32]),
        )?,
        contract_reusing_identities(
            &joined,
            crate::support::CriticalProtocol::ToolEffect,
            1,
            [50, 51, 52, 54],
            operation,
        )?,
    ];
    for other in &reused {
        assert_eq!(other.identity(), contract.identity());
        assert_eq!(other.projection(), contract.projection());
        assert_ne!(other, &contract);
        assert_eq!(
            decide_join(&fresh, other, join, &join_facts),
            Err(ProtocolError::ProtocolMismatch)
        );
        assert_eq!(
            plan_delivery(&joined, other, delivery, &sender, &receiver),
            Err(ProtocolError::ProtocolMismatch)
        );
        assert_eq!(
            plan_recovery(&joined, other, recovery),
            Err(ProtocolError::ProtocolMismatch)
        );
    }
    Ok(())
}
