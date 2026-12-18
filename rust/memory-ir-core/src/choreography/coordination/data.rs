/// Maximum retained messages or effect observations in one bounded session.
pub const MAX_SESSION_MESSAGES: usize = 64;

/// Immutable state of one bounded protocol session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionState {
    pub(crate) session: crate::choreography::SessionIdentity,
    pub(crate) protocol: crate::choreography::ProtocolIdentity,
    pub(crate) projection: crate::choreography::ProjectionIdentity,
    pub(crate) version: u16,
    pub(crate) routes: [crate::choreography::MessageRoute; 4],
    pub(crate) epoch: crate::choreography::ProtocolEpoch,
    pub(crate) checkpoint: crate::choreography::CheckpointIdentity,
    pub(crate) participants: alloc::vec::Vec<super::ParticipantBinding>,
    pub(crate) pending: alloc::vec::Vec<super::MessagePlan>,
    pub(crate) acknowledged: alloc::vec::Vec<super::AcknowledgedMessage>,
    pub(crate) observed_effects: alloc::vec::Vec<super::ObservedEffect>,
}

impl SessionState {
    /// Create an empty session bound to one validated protocol contract.
    ///
    /// The session keeps the contract's identity, projection, version and
    /// routes, which fix its protocol kind, message types and protected
    /// operation. A join, delivery or recovery under any other contract is
    /// refused as a protocol mismatch.
    pub fn new(
        contract: &crate::choreography::ProtocolContract,
        session: crate::choreography::SessionIdentity,
        epoch: crate::choreography::ProtocolEpoch,
        checkpoint: crate::choreography::CheckpointIdentity,
    ) -> Result<Self, crate::choreography::ProtocolError> {
        let fields = [
            (session.is_valid(), "session"),
            (checkpoint.is_valid(), "checkpoint"),
        ];
        for (valid, field) in fields {
            if !valid {
                return Err(crate::choreography::ProtocolError::InvalidIdentity { field });
            }
        }
        Ok(Self {
            session,
            protocol: contract.identity(),
            projection: contract.projection(),
            version: contract.version(),
            routes: core::array::from_fn(|index| contract.routes()[index]),
            epoch,
            checkpoint,
            participants: alloc::vec::Vec::with_capacity(contract.participants().len()),
            pending: alloc::vec::Vec::with_capacity(MAX_SESSION_MESSAGES),
            acknowledged: alloc::vec::Vec::with_capacity(MAX_SESSION_MESSAGES),
            observed_effects: alloc::vec::Vec::with_capacity(MAX_SESSION_MESSAGES),
        })
    }

    /// Return the current session identity.
    #[must_use]
    pub const fn session(&self) -> crate::choreography::SessionIdentity {
        self.session
    }

    /// Return the current protocol identity.
    #[must_use]
    pub const fn protocol(&self) -> crate::choreography::ProtocolIdentity {
        self.protocol
    }

    /// Return the current projection identity.
    #[must_use]
    pub const fn projection(&self) -> crate::choreography::ProjectionIdentity {
        self.projection
    }

    /// Return the current protocol epoch.
    #[must_use]
    pub const fn epoch(&self) -> crate::choreography::ProtocolEpoch {
        self.epoch
    }

    /// Return the current checkpoint identity.
    #[must_use]
    pub const fn checkpoint(&self) -> crate::choreography::CheckpointIdentity {
        self.checkpoint
    }

    /// Return current participant bindings.
    #[must_use]
    pub fn participants(&self) -> &[super::ParticipantBinding] {
        self.participants.as_slice()
    }

    /// Return unacknowledged delivery plans.
    #[must_use]
    pub fn pending(&self) -> &[super::MessagePlan] {
        self.pending.as_slice()
    }

    /// Return observed effects.
    #[must_use]
    pub fn observed_effects(&self) -> &[super::ObservedEffect] {
        self.observed_effects.as_slice()
    }

    pub(super) fn actor_for(
        &self,
        role: crate::choreography::MemoryRole,
    ) -> Option<crate::choreography::ActorIdentity> {
        self.participants
            .iter()
            .find(|binding| binding.role == role)
            .map(|binding| binding.actor)
    }

    pub(super) fn location_for(
        &self,
        role: crate::choreography::MemoryRole,
    ) -> Option<crate::choreography::LocationIdentity> {
        self.participants
            .iter()
            .find(|binding| binding.role == role)
            .map(|binding| binding.location)
    }
}
