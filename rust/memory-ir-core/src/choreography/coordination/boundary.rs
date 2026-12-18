/// Decide whether the shell can execute a protected operation.
///
/// The message plan must be pending in this state; a plan never delivered
/// here, or already acknowledged, is refused as `MessageNotPending`.
/// An effect already observed returns its prior observation. A new effect is
/// refused with `SessionBoundExceeded` once the session holds
/// [`super::MAX_SESSION_MESSAGES`] observations, because [`record_effect`]
/// could not record its observation.
pub fn plan_effect(
    state: &super::SessionState,
    message: super::MessagePlan,
    authority: &super::AuthorityFacts,
) -> Result<super::EffectDecision, crate::choreography::ProtocolError> {
    if !state.pending.contains(&message) {
        return Err(crate::choreography::ProtocolError::MessageNotPending);
    }
    let operation = message
        .protected_operation
        .ok_or(crate::choreography::ProtocolError::NoProtectedOperation)?;
    validate_effect_authority(state, message, authority, operation)?;
    if let Some(observed) = state
        .observed_effects
        .iter()
        .find(|effect| effect.idempotency == message.idempotency)
    {
        return prior_effect(*observed, operation);
    }
    if state.observed_effects.len() >= super::MAX_SESSION_MESSAGES {
        return Err(crate::choreography::ProtocolError::SessionBoundExceeded);
    }
    debug_assert!(state.pending.contains(&message));
    debug_assert!(authority.capabilities.permits(operation));
    Ok(super::EffectDecision::Execute(super::EffectPlan {
        message,
        operation,
    }))
}

/// Validate exact authority at the protected boundary.
pub fn validate_effect_authority(
    state: &super::SessionState,
    message: super::MessagePlan,
    authority: &super::AuthorityFacts,
    operation: crate::choreography::OperationIdentity,
) -> Result<(), crate::choreography::ProtocolError> {
    let is_actor_role_match =
        authority.actor == message.receiver_actor && authority.role == message.to;
    let is_location_match = state.location_for(message.to) == Some(authority.location);
    let is_protocol_match = authority.protocol == state.protocol
        && authority.projection == state.projection
        && message.protocol == state.protocol;
    let is_session_epoch_match = authority.session == state.session
        && authority.epoch == state.epoch
        && message.session == state.session
        && message.epoch == state.epoch;
    if !authority.runtime_seal.is_valid() {
        return Err(crate::choreography::ProtocolError::RuntimeSealMissing);
    }
    if !is_actor_role_match || !is_location_match {
        return Err(crate::choreography::ProtocolError::AuthorityBindingMismatch);
    }
    if !is_protocol_match || !is_session_epoch_match {
        return Err(crate::choreography::ProtocolError::AuthorityBindingMismatch);
    }
    if !authority.capabilities.permits(operation) {
        return Err(crate::choreography::ProtocolError::AuthorityMissing);
    }
    debug_assert!(is_actor_role_match);
    debug_assert!(is_location_match);
    Ok(())
}

/// Return a prior equal effect or reject changed operation data.
pub fn prior_effect(
    observed: super::ObservedEffect,
    operation: crate::choreography::OperationIdentity,
) -> Result<super::EffectDecision, crate::choreography::ProtocolError> {
    if observed.operation == operation {
        Ok(super::EffectDecision::PriorObservation(observed))
    } else {
        Err(crate::choreography::ProtocolError::EffectObservationMismatch)
    }
}

/// Add an observed effect without claiming execution from the plan alone.
pub fn record_effect(
    state: &super::SessionState,
    observation: super::ObservedEffect,
) -> Result<super::SessionState, crate::choreography::ProtocolError> {
    let Some(message) = state
        .pending
        .iter()
        .find(|message| message.idempotency == observation.idempotency)
    else {
        return Err(crate::choreography::ProtocolError::EffectObservationMismatch);
    };
    if message.protected_operation != Some(observation.operation) {
        return Err(crate::choreography::ProtocolError::EffectObservationMismatch);
    }
    if let Some(prior) = state
        .observed_effects
        .iter()
        .find(|effect| effect.idempotency == observation.idempotency)
    {
        return exact_observation(state, *prior, observation);
    }
    if state.observed_effects.len() >= super::MAX_SESSION_MESSAGES {
        return Err(crate::choreography::ProtocolError::SessionBoundExceeded);
    }
    let mut next = state.clone();
    next.observed_effects.push(observation);
    next.observed_effects.sort_unstable();
    debug_assert!(next.observed_effects.len() <= super::MAX_SESSION_MESSAGES);
    debug_assert!(next.observed_effects.binary_search(&observation).is_ok());
    Ok(next)
}

/// Return unchanged state only for an exact repeated observation.
pub fn exact_observation(
    state: &super::SessionState,
    prior: super::ObservedEffect,
    observation: super::ObservedEffect,
) -> Result<super::SessionState, crate::choreography::ProtocolError> {
    if prior == observation {
        Ok(state.clone())
    } else {
        Err(crate::choreography::ProtocolError::EffectObservationMismatch)
    }
}
