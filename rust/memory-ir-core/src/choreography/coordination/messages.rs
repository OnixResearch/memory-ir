/// Request to deliver one typed session message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeliveryRequest {
    /// Current sender actor.
    pub sender_actor: crate::choreography::ActorIdentity,
    /// Current receiver actor.
    pub receiver_actor: crate::choreography::ActorIdentity,
    /// Sending role.
    pub from: crate::choreography::MemoryRole,
    /// Receiving role.
    pub to: crate::choreography::MemoryRole,
    /// Declared message class.
    pub kind: crate::choreography::MessageKind,
    /// Exact message-type identity.
    pub message_type: crate::choreography::MessageTypeIdentity,
    /// Session identity.
    pub session: crate::choreography::SessionIdentity,
    /// Protocol identity.
    pub protocol: crate::choreography::ProtocolIdentity,
    /// Current protocol epoch.
    pub epoch: crate::choreography::ProtocolEpoch,
    /// Delivery idempotency identity.
    pub idempotency: crate::choreography::IdempotencyIdentity,
}

/// An authority-neutral plan to deliver one message.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MessagePlan {
    pub(crate) sender_actor: crate::choreography::ActorIdentity,
    pub(crate) receiver_actor: crate::choreography::ActorIdentity,
    pub(crate) from: crate::choreography::MemoryRole,
    pub(crate) to: crate::choreography::MemoryRole,
    pub(crate) kind: crate::choreography::MessageKind,
    pub(crate) message_type: crate::choreography::MessageTypeIdentity,
    pub(crate) session: crate::choreography::SessionIdentity,
    pub(crate) protocol: crate::choreography::ProtocolIdentity,
    pub(crate) epoch: crate::choreography::ProtocolEpoch,
    pub(crate) idempotency: crate::choreography::IdempotencyIdentity,
    pub(crate) protected_operation: Option<crate::choreography::OperationIdentity>,
}

impl MessagePlan {
    /// Return the sender role.
    #[must_use]
    pub const fn from(self) -> crate::choreography::MemoryRole {
        self.from
    }

    /// Return the receiver role.
    #[must_use]
    pub const fn to(self) -> crate::choreography::MemoryRole {
        self.to
    }

    /// Return the message class.
    #[must_use]
    pub const fn kind(self) -> crate::choreography::MessageKind {
        self.kind
    }

    /// Return the message-type identity.
    #[must_use]
    pub const fn message_type(self) -> crate::choreography::MessageTypeIdentity {
        self.message_type
    }

    /// Return the protocol epoch.
    #[must_use]
    pub const fn epoch(self) -> crate::choreography::ProtocolEpoch {
        self.epoch
    }

    /// Return the delivery idempotency identity.
    #[must_use]
    pub const fn idempotency(self) -> crate::choreography::IdempotencyIdentity {
        self.idempotency
    }

    /// Return the planned protected operation, when present.
    #[must_use]
    pub const fn protected_operation(self) -> Option<crate::choreography::OperationIdentity> {
        self.protected_operation
    }
}

/// Deterministic message-delivery decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeliveryDecision {
    /// Deliver the new plan and retain the returned pending state.
    Deliver {
        /// State with the pending message.
        next: alloc::boxed::Box<super::SessionState>,
        /// Authority-neutral delivery plan.
        plan: MessagePlan,
    },
    /// Return the existing unacknowledged plan without adding state.
    PendingReplay(MessagePlan),
    /// Return the prior acknowledgement without another delivery.
    PriorAcknowledgement(crate::choreography::ReceiptIdentity),
}

/// Observed acknowledgement for one delivered message.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AcknowledgedMessage {
    pub(crate) plan: MessagePlan,
    pub(crate) receipt: crate::choreography::ReceiptIdentity,
}

/// Observed external effect bound to one delivery.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ObservedEffect {
    pub(crate) idempotency: crate::choreography::IdempotencyIdentity,
    pub(crate) operation: crate::choreography::OperationIdentity,
    pub(crate) receipt: crate::choreography::ReceiptIdentity,
}

impl ObservedEffect {
    /// Create a non-ambient effect observation.
    pub fn new(
        idempotency: crate::choreography::IdempotencyIdentity,
        operation: crate::choreography::OperationIdentity,
        receipt: crate::choreography::ReceiptIdentity,
    ) -> Result<Self, crate::choreography::ProtocolError> {
        let fields = [
            (idempotency.is_valid(), "effect-idempotency"),
            (operation.is_valid(), "effect-operation"),
            (receipt.is_valid(), "effect-receipt"),
        ];
        for (valid, field) in fields {
            if !valid {
                return Err(crate::choreography::ProtocolError::InvalidIdentity { field });
            }
        }
        Ok(Self {
            idempotency,
            operation,
            receipt,
        })
    }

    /// Return the observed receipt identity.
    #[must_use]
    pub const fn receipt(self) -> crate::choreography::ReceiptIdentity {
        self.receipt
    }
}

/// Authority-approved request for one protected host effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectPlan {
    /// Delivery that requested the effect.
    pub message: MessagePlan,
    /// Exact protected operation.
    pub operation: crate::choreography::OperationIdentity,
}

/// Decision at one protected effect boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectDecision {
    /// Execute only this authorized plan in the shell.
    Execute(EffectPlan),
    /// Return the prior observation without repeating the effect.
    PriorObservation(ObservedEffect),
}
