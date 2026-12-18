mod routes;
/// One of the four initial authority-sensitive protocols.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CriticalProtocol {
    /// Compile, authorize, commit, and publish one memory epoch.
    MemoryPublication,
    /// Request, authorize, execute, and observe one tool effect.
    ToolEffect,
    /// Propose, evaluate, authorize, and promote one candidate.
    CandidatePromotion,
    /// Detect, plan, authorize, and apply evidence invalidation.
    EvidenceInvalidation,
}

impl CriticalProtocol {
    pub(crate) fn route_shapes(self) -> [routes::RouteShape; 4] {
        if self == Self::MemoryPublication {
            routes::MEMORY_PUBLICATION
        } else if self == Self::ToolEffect {
            routes::TOOL_EFFECT
        } else if self == Self::CandidatePromotion {
            routes::CANDIDATE_PROMOTION
        } else {
            routes::EVIDENCE_INVALIDATION
        }
    }
}

/// A role in the bounded critical-memory protocol family.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MemoryRole {
    /// Produces memory artifacts or rebuilds affected state.
    Compiler,
    /// Decides protected-operation authority.
    Authority,
    /// Owns committed immutable memory epochs.
    Repository,
    /// Publishes an authorized committed epoch.
    Publisher,
    /// Requests a tool effect.
    Requester,
    /// Executes an authorized tool effect.
    Executor,
    /// Records an observed tool effect.
    Observer,
    /// Produces a candidate proposal.
    Proposer,
    /// Evaluates a candidate proposal.
    Evaluator,
    /// Promotes an authorized candidate.
    Promoter,
    /// Detects an evidence invalidation trigger.
    Detector,
}

/// A message class owned by one critical protocol.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MessageKind {
    /// A compiled epoch requests publication authority.
    PublicationProposal,
    /// Authority permits repository commit.
    PublicationDecision,
    /// A committed epoch requests publication.
    PublicationCommit,
    /// Publication observation returns to the compiler.
    PublicationReceipt,
    /// A requester proposes a tool effect.
    ToolRequest,
    /// Authority permits the tool executor to continue.
    ToolDecision,
    /// The executor reports an observed tool result.
    ToolObservation,
    /// The observer returns the bounded result.
    ToolReceipt,
    /// A proposer submits one candidate.
    CandidateProposal,
    /// An evaluator submits one candidate assessment.
    CandidateEvaluation,
    /// Authority permits promotion.
    PromotionDecision,
    /// The promoter returns the promotion observation.
    PromotionReceipt,
    /// A detector submits one invalidation trigger.
    InvalidationTrigger,
    /// The repository submits the affected-set plan.
    InvalidationPlan,
    /// Authority permits the compiler to invalidate and rebuild.
    InvalidationDecision,
    /// The compiler returns the rebuild observation.
    InvalidationReceipt,
}

/// A declared terminal path.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TerminalState {
    /// The protocol completed its bounded communication path.
    Completed,
    /// Authority denied the protected operation.
    Denied,
}

/// Caller-supplied identities for one protocol contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProtocolBindingDraft {
    /// Exact protocol identity.
    pub protocol: super::ProtocolIdentity,
    /// Exact complete endpoint-projection identity.
    pub projection: super::ProjectionIdentity,
    /// Exact message identities in route order.
    pub messages: [super::MessageTypeIdentity; 4],
    /// Exact protected-operation identity.
    pub protected_operation: super::OperationIdentity,
}

/// One directed typed message route.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MessageRoute {
    from: MemoryRole,
    to: MemoryRole,
    kind: MessageKind,
    message_type: super::MessageTypeIdentity,
    protected_operation: Option<super::OperationIdentity>,
}

impl MessageRoute {
    /// Return the sending role.
    #[must_use]
    pub const fn from(self) -> MemoryRole {
        self.from
    }

    /// Return the receiving role.
    #[must_use]
    pub const fn to(self) -> MemoryRole {
        self.to
    }

    /// Return the message class.
    #[must_use]
    pub const fn kind(self) -> MessageKind {
        self.kind
    }

    /// Return the exact message-type identity.
    #[must_use]
    pub const fn message_type(self) -> super::MessageTypeIdentity {
        self.message_type
    }

    /// Return the operation requested at this route, when present.
    #[must_use]
    pub const fn protected_operation(self) -> Option<super::OperationIdentity> {
        self.protected_operation
    }
}

/// Validated contract for one critical protocol version.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtocolContract {
    kind: CriticalProtocol,
    version: u16,
    identity: super::ProtocolIdentity,
    projection: super::ProjectionIdentity,
    participants: alloc::vec::Vec<MemoryRole>,
    routes: alloc::vec::Vec<MessageRoute>,
    terminals: [TerminalState; 2],
}

impl ProtocolContract {
    /// Validate exact identities and build the fixed protocol route contract.
    pub fn new(
        kind: CriticalProtocol,
        version: u16,
        draft: ProtocolBindingDraft,
    ) -> Result<Self, super::ProtocolError> {
        validate_version_and_identities(version, draft)?;
        validate_message_types(draft.messages)?;
        let shapes = kind.route_shapes();
        let mut contract_routes = alloc::vec::Vec::with_capacity(shapes.len());
        let mut participants = alloc::vec::Vec::with_capacity(shapes.len());
        for (index, shape) in shapes.into_iter().enumerate() {
            participants = routes::with_participant(participants, shape.from);
            participants = routes::with_participant(participants, shape.to);
            contract_routes.push(MessageRoute {
                from: shape.from,
                to: shape.to,
                kind: shape.kind,
                message_type: draft.messages[index],
                protected_operation: shape.protected.then_some(draft.protected_operation),
            });
        }
        participants.sort_unstable();
        debug_assert_eq!(contract_routes.len(), 4);
        debug_assert_eq!(participants.len(), 4);
        Ok(Self {
            kind,
            version,
            identity: draft.protocol,
            projection: draft.projection,
            participants,
            routes: contract_routes,
            terminals: [TerminalState::Completed, TerminalState::Denied],
        })
    }

    /// Return the protocol family.
    #[must_use]
    pub const fn kind(&self) -> CriticalProtocol {
        self.kind
    }

    /// Return the nonzero protocol version.
    #[must_use]
    pub const fn version(&self) -> u16 {
        self.version
    }

    /// Return the exact protocol identity.
    #[must_use]
    pub const fn identity(&self) -> super::ProtocolIdentity {
        self.identity
    }

    /// Return the complete endpoint-projection identity.
    #[must_use]
    pub const fn projection(&self) -> super::ProjectionIdentity {
        self.projection
    }

    /// Return the declared participant roles.
    #[must_use]
    pub fn participants(&self) -> &[MemoryRole] {
        self.participants.as_slice()
    }

    /// Return the ordered message routes.
    #[must_use]
    pub fn routes(&self) -> &[MessageRoute] {
        self.routes.as_slice()
    }

    /// Return the allowed terminal states.
    #[must_use]
    pub const fn terminals(&self) -> &[TerminalState; 2] {
        &self.terminals
    }

    /// Find an exact declared message route.
    #[must_use]
    pub fn find_route(
        &self,
        from: MemoryRole,
        to: MemoryRole,
        kind: MessageKind,
        message_type: super::MessageTypeIdentity,
    ) -> Option<MessageRoute> {
        self.routes.iter().copied().find(|route| {
            route.from == from
                && route.to == to
                && route.kind == kind
                && route.message_type == message_type
        })
    }
}

fn validate_version_and_identities(
    version: u16,
    draft: ProtocolBindingDraft,
) -> Result<(), super::ProtocolError> {
    if version == 0 {
        return Err(super::ProtocolError::InvalidVersion);
    }
    let fields = [
        (draft.protocol.is_valid(), "protocol"),
        (draft.projection.is_valid(), "projection"),
        (draft.protected_operation.is_valid(), "protected-operation"),
    ];
    for (valid, field) in fields {
        if !valid {
            return Err(super::ProtocolError::InvalidIdentity { field });
        }
    }
    Ok(())
}

fn validate_message_types(
    messages: [super::MessageTypeIdentity; 4],
) -> Result<(), super::ProtocolError> {
    if messages.iter().any(|identity| !identity.is_valid()) {
        return Err(super::ProtocolError::InvalidIdentity {
            field: "message-type",
        });
    }
    for index in 0..messages.len() {
        if messages[..index].contains(&messages[index]) {
            return Err(super::ProtocolError::DuplicateMessageType);
        }
    }
    Ok(())
}
