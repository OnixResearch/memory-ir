//! Pure session, authority, delivery, effect-plan, and recovery policy.
//!
//! Choregraph owns global projectability and endpoint projection. This module
//! receives exact projection identities and owns Neural Stream runtime policy.
//! It performs no transport, persistence, clock, authority lookup, or effect.

mod coordination;
mod identity;
mod issue;
mod model;
mod repair;

pub use coordination::{
    decide_join, plan_delivery, plan_effect, record_acknowledgement, record_effect,
    AcknowledgedMessage, AuthorityFacts, CapabilityDraft, CapabilityFacts, DeliveryDecision,
    DeliveryRequest, EffectDecision, EffectPlan, JoinDecision, JoinRequest, MessagePlan,
    ObservedEffect, ParticipantBinding, SessionState, MAX_SESSION_MESSAGES,
};
pub use identity::{
    ActorIdentity, CheckpointIdentity, IdempotencyIdentity, LocationIdentity, MessageTypeIdentity,
    OperationIdentity, ProjectionIdentity, ProtocolEpoch, ProtocolIdentity, ReceiptIdentity,
    RuntimeSealIdentity, SessionIdentity,
};
pub use issue::ProtocolError;
pub use model::{
    CriticalProtocol, MemoryRole, MessageKind, MessageRoute, ProtocolBindingDraft,
    ProtocolContract, TerminalState,
};
pub use repair::{plan_recovery, RecoveryPlan, RecoveryRequest, SuppressedReplay};
