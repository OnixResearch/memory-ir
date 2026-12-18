/// Decide whether one actor can join one declared role.
///
/// The joining actor must be present: the all-zero identity is refused as an
/// invalid `join-actor`, as recovery refuses an absent replacement actor.
pub fn decide_join(
    state: &super::SessionState,
    contract: &crate::choreography::ProtocolContract,
    request: super::JoinRequest,
    authority: &super::AuthorityFacts,
) -> Result<super::JoinDecision, crate::choreography::ProtocolError> {
    validate_state_contract(state, contract)?;
    validate_request_binding(state, request.session, request.protocol, request.epoch)?;
    if !request.actor.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "join-actor",
        });
    }
    validate_authority(
        state,
        authority,
        request.actor,
        request.role,
        request.location,
    )?;
    if !authority.capabilities.can_join {
        return Err(crate::choreography::ProtocolError::AuthorityMissing);
    }
    if !contract.participants().contains(&request.role) {
        return Err(crate::choreography::ProtocolError::RoleNotDeclared);
    }
    if let Some(binding) = state
        .participants
        .iter()
        .find(|binding| binding.role == request.role)
    {
        return super::permissions::existing_join(state, binding, request.actor, request.location);
    }
    if state
        .participants
        .iter()
        .any(|binding| binding.actor == request.actor)
    {
        return Err(crate::choreography::ProtocolError::ActorAlreadyBound);
    }
    let mut next = state.clone();
    next.participants.push(super::ParticipantBinding {
        role: request.role,
        actor: request.actor,
        location: request.location,
    });
    next.participants.sort_unstable();
    debug_assert!(next.participants.len() <= contract.participants().len());
    debug_assert_eq!(next.actor_for(request.role), Some(request.actor));
    Ok(super::JoinDecision::Joined(next))
}

/// Decide whether one typed message can enter the pending-delivery set.
///
/// An idempotency key names one message. A key whose effect was observed stays
/// bound to that operation after recovery suppresses its delivery, so only a
/// message requesting the same operation may reuse it; any other is refused as
/// `ConflictingReplay`.
pub fn plan_delivery(
    state: &super::SessionState,
    contract: &crate::choreography::ProtocolContract,
    request: super::DeliveryRequest,
    sender_authority: &super::AuthorityFacts,
    receiver_authority: &super::AuthorityFacts,
) -> Result<super::DeliveryDecision, crate::choreography::ProtocolError> {
    let route = validate_delivery(
        state,
        contract,
        request,
        sender_authority,
        receiver_authority,
    )?;
    let plan = message_plan(request, route.protected_operation());
    if let Some(decision) = replay_decision(state, plan)? {
        return Ok(decision);
    }
    let retained = state
        .pending
        .len()
        .checked_add(state.acknowledged.len())
        .ok_or(crate::choreography::ProtocolError::SessionBoundExceeded)?;
    if retained >= super::MAX_SESSION_MESSAGES {
        return Err(crate::choreography::ProtocolError::SessionBoundExceeded);
    }
    let mut next = state.clone();
    next.pending.push(plan);
    next.pending.sort_unstable();
    debug_assert!(next.pending.len() <= super::MAX_SESSION_MESSAGES);
    debug_assert!(next.pending.binary_search(&plan).is_ok());
    Ok(super::DeliveryDecision::Deliver {
        next: alloc::boxed::Box::new(next),
        plan,
    })
}

fn validate_delivery(
    state: &super::SessionState,
    contract: &crate::choreography::ProtocolContract,
    request: super::DeliveryRequest,
    sender_authority: &super::AuthorityFacts,
    receiver_authority: &super::AuthorityFacts,
) -> Result<crate::choreography::MessageRoute, crate::choreography::ProtocolError> {
    validate_state_contract(state, contract)?;
    validate_request_binding(state, request.session, request.protocol, request.epoch)?;
    if !request.idempotency.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "delivery-idempotency",
        });
    }
    validate_participants(state, request)?;
    let sender_location = state
        .location_for(request.from)
        .ok_or(crate::choreography::ProtocolError::SenderBindingMismatch)?;
    let receiver_location = state
        .location_for(request.to)
        .ok_or(crate::choreography::ProtocolError::ReceiverBindingMismatch)?;
    validate_authority(
        state,
        sender_authority,
        request.sender_actor,
        request.from,
        sender_location,
    )?;
    validate_authority(
        state,
        receiver_authority,
        request.receiver_actor,
        request.to,
        receiver_location,
    )?;
    if !sender_authority.capabilities.can_send || !receiver_authority.capabilities.can_receive {
        return Err(crate::choreography::ProtocolError::AuthorityMissing);
    }
    let route = contract
        .find_route(request.from, request.to, request.kind, request.message_type)
        .ok_or(crate::choreography::ProtocolError::RouteNotDeclared)?;
    debug_assert_eq!(route.from(), request.from);
    debug_assert_eq!(route.to(), request.to);
    Ok(route)
}

/// Validate current sender and receiver actor bindings.
pub fn validate_participants(
    state: &super::SessionState,
    request: super::DeliveryRequest,
) -> Result<(), crate::choreography::ProtocolError> {
    if state.actor_for(request.from) != Some(request.sender_actor) {
        return Err(crate::choreography::ProtocolError::SenderBindingMismatch);
    }
    if state.actor_for(request.to) != Some(request.receiver_actor) {
        return Err(crate::choreography::ProtocolError::ReceiverBindingMismatch);
    }
    Ok(())
}

const fn message_plan(
    request: super::DeliveryRequest,
    protected_operation: Option<crate::choreography::OperationIdentity>,
) -> super::MessagePlan {
    super::MessagePlan {
        sender_actor: request.sender_actor,
        receiver_actor: request.receiver_actor,
        from: request.from,
        to: request.to,
        kind: request.kind,
        message_type: request.message_type,
        session: request.session,
        protocol: request.protocol,
        epoch: request.epoch,
        idempotency: request.idempotency,
        protected_operation,
    }
}

/// Return an exact replay decision when the identity already exists, or refuse
/// a key whose observed effect names another operation.
pub fn replay_decision(
    state: &super::SessionState,
    plan: super::MessagePlan,
) -> Result<Option<super::DeliveryDecision>, crate::choreography::ProtocolError> {
    if let Some(prior) = state
        .acknowledged
        .iter()
        .find(|prior| prior.plan.idempotency == plan.idempotency)
    {
        return exact_acknowledgement(*prior, plan).map(Some);
    }
    if let Some(prior) = state
        .pending
        .iter()
        .find(|prior| prior.idempotency == plan.idempotency)
    {
        return exact_pending(*prior, plan).map(Some);
    }
    let observed = state
        .observed_effects
        .iter()
        .find(|effect| effect.idempotency == plan.idempotency);
    if observed.is_some_and(|effect| plan.protected_operation != Some(effect.operation)) {
        return Err(crate::choreography::ProtocolError::ConflictingReplay);
    }
    Ok(None)
}

/// Compare one prior acknowledgement with a proposed replay.
pub fn exact_acknowledgement(
    prior: super::AcknowledgedMessage,
    plan: super::MessagePlan,
) -> Result<super::DeliveryDecision, crate::choreography::ProtocolError> {
    if prior.plan == plan {
        Ok(super::DeliveryDecision::PriorAcknowledgement(prior.receipt))
    } else {
        Err(crate::choreography::ProtocolError::ConflictingReplay)
    }
}

/// Compare one pending delivery with a proposed replay.
pub fn exact_pending(
    prior: super::MessagePlan,
    plan: super::MessagePlan,
) -> Result<super::DeliveryDecision, crate::choreography::ProtocolError> {
    if prior == plan {
        Ok(super::DeliveryDecision::PendingReplay(prior))
    } else {
        Err(crate::choreography::ProtocolError::ConflictingReplay)
    }
}

/// Record a matching acknowledgement after the shell observes delivery.
pub fn record_acknowledgement(
    state: &super::SessionState,
    plan: super::MessagePlan,
    receipt: crate::choreography::ReceiptIdentity,
) -> Result<super::SessionState, crate::choreography::ProtocolError> {
    if !receipt.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "acknowledgement-receipt",
        });
    }
    let Some(index) = state.pending.iter().position(|pending| *pending == plan) else {
        return Err(crate::choreography::ProtocolError::AcknowledgementMismatch);
    };
    let mut next = state.clone();
    next.pending.remove(index);
    next.acknowledged
        .push(super::AcknowledgedMessage { plan, receipt });
    next.acknowledged.sort_unstable();
    debug_assert!(!next.pending.contains(&plan));
    debug_assert!(next.acknowledged.len() <= super::MAX_SESSION_MESSAGES);
    Ok(next)
}

pub(crate) fn validate_state_contract(
    state: &super::SessionState,
    contract: &crate::choreography::ProtocolContract,
) -> Result<(), crate::choreography::ProtocolError> {
    if state.protocol != contract.identity() {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    if state.projection != contract.projection() {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    if state.version != contract.version() {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    if state.routes.as_slice() != contract.routes() {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    Ok(())
}

/// Validate session, protocol, and epoch identity equality.
pub fn validate_request_binding(
    state: &super::SessionState,
    session: crate::choreography::SessionIdentity,
    protocol: crate::choreography::ProtocolIdentity,
    epoch: crate::choreography::ProtocolEpoch,
) -> Result<(), crate::choreography::ProtocolError> {
    if state.session != session {
        return Err(crate::choreography::ProtocolError::SessionMismatch);
    }
    if state.protocol != protocol {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    if state.epoch != epoch {
        return Err(crate::choreography::ProtocolError::EpochMismatch);
    }
    Ok(())
}

/// Validate the supplied actor authority against current session state.
pub fn validate_authority(
    state: &super::SessionState,
    authority: &super::AuthorityFacts,
    actor: crate::choreography::ActorIdentity,
    role: crate::choreography::MemoryRole,
    location: crate::choreography::LocationIdentity,
) -> Result<(), crate::choreography::ProtocolError> {
    if !authority.runtime_seal.is_valid() {
        return Err(crate::choreography::ProtocolError::RuntimeSealMissing);
    }
    let is_actor_role_match = authority.actor == actor && authority.role == role;
    let is_location_match = authority.location == location && location.is_valid();
    let is_protocol_match =
        authority.protocol == state.protocol && authority.projection == state.projection;
    let is_session_epoch_match =
        authority.session == state.session && authority.epoch == state.epoch;
    if !is_actor_role_match || !is_location_match {
        return Err(crate::choreography::ProtocolError::AuthorityBindingMismatch);
    }
    if !is_protocol_match || !is_session_epoch_match {
        return Err(crate::choreography::ProtocolError::AuthorityBindingMismatch);
    }
    Ok(())
}
