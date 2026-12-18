/// Explicit request to replace one actor and advance one session epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryRequest {
    /// Session that enters recovery.
    pub session: crate::choreography::SessionIdentity,
    /// Protocol that enters recovery.
    pub protocol: crate::choreography::ProtocolIdentity,
    /// Current session epoch.
    pub current_epoch: crate::choreography::ProtocolEpoch,
    /// Exact successor epoch.
    pub next_epoch: crate::choreography::ProtocolEpoch,
    /// Current checkpoint.
    pub checkpoint: crate::choreography::CheckpointIdentity,
    /// New checkpoint for the recovered state.
    pub next_checkpoint: crate::choreography::CheckpointIdentity,
    /// Role whose actor failed.
    pub failed_role: crate::choreography::MemoryRole,
    /// Failed actor identity.
    pub failed_actor: crate::choreography::ActorIdentity,
    /// Replacement actor identity.
    pub replacement_actor: crate::choreography::ActorIdentity,
    /// Replacement actor location.
    pub replacement_location: crate::choreography::LocationIdentity,
}

/// One pending delivery suppressed because its external effect was observed.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SuppressedReplay {
    /// Delivery idempotency identity.
    pub idempotency: crate::choreography::IdempotencyIdentity,
    /// Prior observed-effect receipt.
    pub receipt: crate::choreography::ReceiptIdentity,
}

/// Immutable next state and bounded replay actions after recovery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryPlan {
    state: crate::choreography::SessionState,
    replay: alloc::vec::Vec<crate::choreography::MessagePlan>,
    suppressed: alloc::vec::Vec<SuppressedReplay>,
}

impl RecoveryPlan {
    /// Return the recovered session state.
    #[must_use]
    pub const fn state(&self) -> &crate::choreography::SessionState {
        &self.state
    }

    /// Return unacknowledged idempotent messages to replay.
    #[must_use]
    pub fn replay(&self) -> &[crate::choreography::MessagePlan] {
        self.replay.as_slice()
    }

    /// Return deliveries replaced by prior observed-effect receipts.
    #[must_use]
    pub fn suppressed(&self) -> &[SuppressedReplay] {
        self.suppressed.as_slice()
    }
}

struct RebasedPending {
    pending: alloc::vec::Vec<crate::choreography::MessagePlan>,
    replay: alloc::vec::Vec<crate::choreography::MessagePlan>,
    suppressed: alloc::vec::Vec<SuppressedReplay>,
}

/// Plan an epoch-fenced actor replacement without executing runtime effects.
///
/// The failed role must be declared by the contract (otherwise
/// `RoleNotDeclared`) and currently held (otherwise `RoleNotBound`) by the
/// failed actor (otherwise `FailedActorMismatch`).
pub fn plan_recovery(
    state: &crate::choreography::SessionState,
    contract: &crate::choreography::ProtocolContract,
    request: RecoveryRequest,
) -> Result<RecoveryPlan, crate::choreography::ProtocolError> {
    super::coordination::flow::validate_state_contract(state, contract)?;
    validate_request(state, request)?;
    let index = replacement_index(state, contract, request)?;
    let rebased = rebase_pending(state, request)?;
    let mut next = state.clone();
    next.epoch = request.next_epoch;
    next.checkpoint = request.next_checkpoint;
    next.participants[index].actor = request.replacement_actor;
    next.participants[index].location = request.replacement_location;
    next.pending = rebased.pending;
    debug_assert_eq!(next.epoch, request.next_epoch);
    debug_assert_eq!(next.participants[index].actor, request.replacement_actor);
    debug_assert_eq!(
        next.participants[index].location,
        request.replacement_location
    );
    Ok(RecoveryPlan {
        state: next,
        replay: rebased.replay,
        suppressed: rebased.suppressed,
    })
}

fn replacement_index(
    state: &crate::choreography::SessionState,
    contract: &crate::choreography::ProtocolContract,
    request: RecoveryRequest,
) -> Result<usize, crate::choreography::ProtocolError> {
    if !contract.participants().contains(&request.failed_role) {
        return Err(crate::choreography::ProtocolError::RoleNotDeclared);
    }
    let Some(index) = state
        .participants
        .iter()
        .position(|binding| binding.role == request.failed_role)
    else {
        return Err(crate::choreography::ProtocolError::RoleNotBound);
    };
    if state.participants[index].actor != request.failed_actor {
        return Err(crate::choreography::ProtocolError::FailedActorMismatch);
    }
    validate_replacement_actor(state, request)?;
    Ok(index)
}

/// Validate that one replacement is distinct and unbound.
pub fn validate_replacement_actor(
    state: &crate::choreography::SessionState,
    request: RecoveryRequest,
) -> Result<(), crate::choreography::ProtocolError> {
    if request.replacement_actor == request.failed_actor {
        return Err(crate::choreography::ProtocolError::ReplacementActorUnchanged);
    }
    if !request.replacement_actor.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "replacement-actor",
        });
    }
    if !request.replacement_location.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "replacement-location",
        });
    }
    if state
        .participants
        .iter()
        .any(|binding| binding.actor == request.replacement_actor)
    {
        return Err(crate::choreography::ProtocolError::ReplacementActorAlreadyBound);
    }
    debug_assert_ne!(request.replacement_actor, request.failed_actor);
    debug_assert!(request.replacement_location.bytes() != [0; 32]);
    Ok(())
}

fn rebase_pending(
    state: &crate::choreography::SessionState,
    request: RecoveryRequest,
) -> Result<RebasedPending, crate::choreography::ProtocolError> {
    let mut pending = alloc::vec::Vec::with_capacity(state.pending.len());
    let mut replay = alloc::vec::Vec::with_capacity(state.pending.len());
    let mut suppressed = alloc::vec::Vec::with_capacity(state.pending.len());
    for prior in &state.pending {
        let rebased = rebase_message(*prior, request);
        if let Some(observed) = matching_effect(state, *prior)? {
            suppressed.push(SuppressedReplay {
                idempotency: prior.idempotency,
                receipt: observed.receipt,
            });
        } else {
            pending.push(rebased);
            replay.push(rebased);
        }
    }
    pending.sort_unstable();
    replay.sort_unstable();
    suppressed.sort_unstable();
    debug_assert!(pending.len() <= state.pending.len());
    debug_assert_eq!(pending, replay);
    Ok(RebasedPending {
        pending,
        replay,
        suppressed,
    })
}

/// Rebind one pending message to the successor epoch and actor.
pub fn rebase_message(
    mut message: crate::choreography::MessagePlan,
    request: RecoveryRequest,
) -> crate::choreography::MessagePlan {
    message.epoch = request.next_epoch;
    if message.from == request.failed_role {
        message.sender_actor = request.replacement_actor;
    }
    if message.to == request.failed_role {
        message.receiver_actor = request.replacement_actor;
    }
    message
}

/// Find an equal observed effect or reject an inconsistent observation.
pub fn matching_effect(
    state: &crate::choreography::SessionState,
    pending: crate::choreography::MessagePlan,
) -> Result<Option<crate::choreography::ObservedEffect>, crate::choreography::ProtocolError> {
    let observed = state
        .observed_effects
        .iter()
        .find(|effect| effect.idempotency == pending.idempotency)
        .copied();
    if observed.is_some_and(|effect| pending.protected_operation != Some(effect.operation)) {
        return Err(crate::choreography::ProtocolError::EffectObservationMismatch);
    }
    Ok(observed)
}

fn validate_request(
    state: &crate::choreography::SessionState,
    request: RecoveryRequest,
) -> Result<(), crate::choreography::ProtocolError> {
    if request.session != state.session {
        return Err(crate::choreography::ProtocolError::SessionMismatch);
    }
    if request.protocol != state.protocol {
        return Err(crate::choreography::ProtocolError::ProtocolMismatch);
    }
    if request.current_epoch != state.epoch || request.next_epoch != state.epoch.successor()? {
        return Err(crate::choreography::ProtocolError::EpochMismatch);
    }
    validate_checkpoint(state, request)
}

/// Validate the old and replacement checkpoint identities.
pub fn validate_checkpoint(
    state: &crate::choreography::SessionState,
    request: RecoveryRequest,
) -> Result<(), crate::choreography::ProtocolError> {
    if request.checkpoint != state.checkpoint {
        return Err(crate::choreography::ProtocolError::CheckpointMismatch);
    }
    if !request.next_checkpoint.is_valid() {
        return Err(crate::choreography::ProtocolError::InvalidIdentity {
            field: "next-checkpoint",
        });
    }
    if request.next_checkpoint == request.checkpoint {
        return Err(crate::choreography::ProtocolError::CheckpointUnchanged);
    }
    Ok(())
}
