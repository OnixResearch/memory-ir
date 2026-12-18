/// Explicit authority capabilities before validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityDraft {
    /// Whether the actor can join the role.
    pub can_join: bool,
    /// Whether the actor can send a session message.
    pub can_send: bool,
    /// Whether the actor can receive a session message.
    pub can_receive: bool,
    /// Exact protected operations.
    pub operations: alloc::vec::Vec<crate::choreography::OperationIdentity>,
}

/// Explicit authority capabilities for one actor observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityFacts {
    /// Whether the actor can join the role.
    pub can_join: bool,
    /// Whether the actor can send a session message.
    pub can_send: bool,
    /// Whether the actor can receive a session message.
    pub can_receive: bool,
    operations: alloc::vec::Vec<crate::choreography::OperationIdentity>,
}

impl CapabilityFacts {
    /// Validate an exact operation set: every operation must be present and
    /// named once. The set is stored sorted and has no size bound.
    ///
    /// An absent operation is an invalid `authority-operation`; one named
    /// twice, wherever the repeat appears, is a `DuplicateOperation`.
    pub fn new(mut draft: CapabilityDraft) -> Result<Self, crate::choreography::ProtocolError> {
        if draft.operations.iter().any(|identity| !identity.is_valid()) {
            return Err(crate::choreography::ProtocolError::InvalidIdentity {
                field: "authority-operation",
            });
        }
        draft.operations.sort_unstable();
        if draft.operations.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(crate::choreography::ProtocolError::DuplicateOperation);
        }
        Ok(Self {
            can_join: draft.can_join,
            can_send: draft.can_send,
            can_receive: draft.can_receive,
            operations: draft.operations,
        })
    }

    /// Return exact permitted operations.
    #[must_use]
    pub fn operations(&self) -> &[crate::choreography::OperationIdentity] {
        self.operations.as_slice()
    }

    pub(super) fn permits(&self, operation: crate::choreography::OperationIdentity) -> bool {
        self.operations.binary_search(&operation).is_ok()
    }
}

/// Current authority facts supplied by the runtime shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Actor observed by the authority adapter.
    pub actor: crate::choreography::ActorIdentity,
    /// Role observed by the authority adapter.
    pub role: crate::choreography::MemoryRole,
    /// Actor location observed by the authority adapter.
    pub location: crate::choreography::LocationIdentity,
    /// Session bound by the authority seal.
    pub session: crate::choreography::SessionIdentity,
    /// Protocol bound by the authority seal.
    pub protocol: crate::choreography::ProtocolIdentity,
    /// Projection bound by the authority seal.
    pub projection: crate::choreography::ProjectionIdentity,
    /// Epoch bound by the authority seal.
    pub epoch: crate::choreography::ProtocolEpoch,
    /// Exact runtime authority-seal identity.
    pub runtime_seal: crate::choreography::RuntimeSealIdentity,
    /// Explicit capability facts.
    pub capabilities: CapabilityFacts,
}

/// Current binding between one role and one actor instance.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ParticipantBinding {
    /// Bound protocol role.
    pub role: crate::choreography::MemoryRole,
    /// Current actor instance.
    pub actor: crate::choreography::ActorIdentity,
    /// Current actor location.
    pub location: crate::choreography::LocationIdentity,
}

/// Request to bind one actor to one protocol role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JoinRequest {
    /// Actor that requests the role.
    pub actor: crate::choreography::ActorIdentity,
    /// Requested role.
    pub role: crate::choreography::MemoryRole,
    /// Requested actor location.
    pub location: crate::choreography::LocationIdentity,
    /// Requested session.
    pub session: crate::choreography::SessionIdentity,
    /// Requested protocol.
    pub protocol: crate::choreography::ProtocolIdentity,
    /// Requested epoch.
    pub epoch: crate::choreography::ProtocolEpoch,
}

/// Result of deterministic role admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JoinDecision {
    /// The actor received the role in the returned state.
    Joined(super::SessionState),
    /// The actor already held the exact role.
    Existing(super::SessionState),
}

/// Return an existing equal join or reject an occupied role.
pub fn existing_join(
    state: &super::SessionState,
    binding: &ParticipantBinding,
    actor: crate::choreography::ActorIdentity,
    location: crate::choreography::LocationIdentity,
) -> Result<JoinDecision, crate::choreography::ProtocolError> {
    if binding.actor == actor && binding.location == location {
        Ok(JoinDecision::Existing(state.clone()))
    } else {
        Err(crate::choreography::ProtocolError::RoleOccupied)
    }
}
