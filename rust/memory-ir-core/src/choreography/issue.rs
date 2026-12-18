/// Deterministic rejection from critical-memory choreography policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    /// A required identity contains only zero bytes.
    InvalidIdentity {
        /// Stable field name.
        field: &'static str,
    },
    /// The protocol version is zero.
    InvalidVersion,
    /// The protocol epoch is zero.
    InvalidEpoch,
    /// The protocol epoch cannot advance.
    EpochOverflow,
    /// Two message slots use the same identity.
    DuplicateMessageType,
    /// An authority capability set names the same operation twice.
    DuplicateOperation,
    /// A bounded session collection reached its fixed maximum.
    SessionBoundExceeded,
    /// A role is outside the selected critical protocol.
    RoleNotDeclared,
    /// A declared role has no current actor binding.
    RoleNotBound,
    /// A requested message route is outside the selected protocol.
    RouteNotDeclared,
    /// The session identity differs from current state.
    SessionMismatch,
    /// The protocol identity, or the contract it names, differs from the one
    /// bound to current state.
    ProtocolMismatch,
    /// The protocol epoch differs from current state.
    EpochMismatch,
    /// The checkpoint differs from current state.
    CheckpointMismatch,
    /// The authority facts name another actor or role.
    AuthorityBindingMismatch,
    /// The authority facts lack the required session capability.
    AuthorityMissing,
    /// The runtime seal is absent.
    RuntimeSealMissing,
    /// A role already belongs to another actor.
    RoleOccupied,
    /// An actor already owns another role.
    ActorAlreadyBound,
    /// A message sender does not match the current role binding.
    SenderBindingMismatch,
    /// A message receiver does not match the current role binding.
    ReceiverBindingMismatch,
    /// An idempotency identity was reused for different message data.
    ConflictingReplay,
    /// The acknowledgement does not match a pending message.
    AcknowledgementMismatch,
    /// A protected effect names a message plan that is not pending.
    MessageNotPending,
    /// A protected operation was requested for an unprotected route.
    NoProtectedOperation,
    /// An effect observation differs from the planned operation.
    EffectObservationMismatch,
    /// The failed actor is not the current role owner.
    FailedActorMismatch,
    /// The replacement actor equals the failed actor.
    ReplacementActorUnchanged,
    /// The replacement actor already owns a session role.
    ReplacementActorAlreadyBound,
    /// The next checkpoint equals the prior checkpoint.
    CheckpointUnchanged,
}
