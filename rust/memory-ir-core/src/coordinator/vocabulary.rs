/// Exact typed-skill operation name for belief inspection.
pub const INSPECT_BELIEF: &str = "inspect-belief";
/// Exact typed-skill operation name for a session progress update.
pub const PROPOSE_PROGRESS_UPDATE: &str = "propose-progress-update";
/// Exact typed-skill operation name for experience recall.
pub const RECALL_EXPERIENCE: &str = "recall-experience";
/// Exact typed-skill operation name for a buffered memory note.
pub const PROPOSE_MEMORY_NOTE: &str = "propose-memory-note";

/// The only four runtime coordination actions.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ActionKind {
    /// Read one Belief entry.
    InspectBelief,
    /// Stage one ephemeral Progress update.
    ProposeProgressUpdate,
    /// Retrieve one Experience entry.
    RecallExperience,
    /// Buffer one memory note for epoch-boundary consolidation.
    ProposeMemoryNote,
}

/// Every action kind in protocol order.
pub const ACTION_KINDS: [ActionKind; 4] = [
    ActionKind::InspectBelief,
    ActionKind::ProposeProgressUpdate,
    ActionKind::RecallExperience,
    ActionKind::ProposeMemoryNote,
];

impl ActionKind {
    /// Exact typed-skill operation name.
    #[must_use]
    pub const fn operation_name(self) -> &'static str {
        if matches!(self, Self::InspectBelief) {
            INSPECT_BELIEF
        } else if matches!(self, Self::ProposeProgressUpdate) {
            PROPOSE_PROGRESS_UPDATE
        } else if matches!(self, Self::RecallExperience) {
            RECALL_EXPERIENCE
        } else {
            PROPOSE_MEMORY_NOTE
        }
    }

    /// View whose entries the action targets, when any.
    #[must_use]
    pub const fn view(self) -> Option<super::ViewKind> {
        if matches!(self, Self::InspectBelief) {
            Some(super::ViewKind::Belief)
        } else if matches!(self, Self::ProposeProgressUpdate) {
            Some(super::ViewKind::Progress)
        } else if matches!(self, Self::RecallExperience) {
            Some(super::ViewKind::Experience)
        } else {
            None
        }
    }
}

/// Exact operation identities bound by the typed-skill registry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationBindings {
    /// `inspect-belief` operation identity.
    pub inspect_belief: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// `propose-progress-update` operation identity.
    pub propose_progress_update: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// `recall-experience` operation identity.
    pub recall_experience: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// `propose-memory-note` operation identity.
    pub propose_memory_note: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl OperationBindings {
    /// Operation identity bound to one action kind.
    #[must_use]
    pub const fn operation(
        &self,
        kind: ActionKind,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        if matches!(kind, ActionKind::InspectBelief) {
            self.inspect_belief
        } else if matches!(kind, ActionKind::ProposeProgressUpdate) {
            self.propose_progress_update
        } else if matches!(kind, ActionKind::RecallExperience) {
            self.recall_experience
        } else {
            self.propose_memory_note
        }
    }
}

/// Frozen action protocol identity and its operation bindings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Protocol {
    /// Protocol identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact operation identities.
    pub operations: OperationBindings,
}

/// Untrusted action shape decoded by a shell from policy output.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionDraft {
    /// Protocol identity the policy claims to follow.
    pub protocol: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Operation name emitted by the policy.
    pub operation_name: alloc::string::String,
    /// Operation identity emitted by the policy.
    pub operation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Target or note identity.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Typed action proposal. It remains a proposal until admission succeeds.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Proposal {
    /// Action kind.
    pub kind: ActionKind,
    /// Target or note identity.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Protocol identity.
    pub protocol: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Why a policy output did not decode into a typed proposal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeError {
    /// The output requested a direct repository commit.
    CommitRequested,
    /// The operation name is not one of the four protocol operations.
    UnknownOperation,
    /// The protocol itself is incomplete or ambiguous.
    InvalidProtocol,
    /// The claimed protocol differs from the frozen protocol.
    ProtocolMismatch,
    /// The operation identity differs from the registry binding.
    OperationMismatch,
    /// The subject identity is absent.
    MissingSubject,
}

/// Decode an untrusted draft into one typed proposal or reject it.
pub fn decode_action(draft: &ActionDraft, protocol: &Protocol) -> Result<Proposal, DecodeError> {
    if draft.operation_name.contains("commit") {
        return Err(DecodeError::CommitRequested);
    }
    let kind = ACTION_KINDS
        .into_iter()
        .find(|kind| kind.operation_name() == draft.operation_name)
        .ok_or(DecodeError::UnknownOperation)?;
    if !is_protocol_valid(protocol) {
        return Err(DecodeError::InvalidProtocol);
    }
    if draft.protocol != protocol.identity {
        return Err(DecodeError::ProtocolMismatch);
    }
    if draft.operation != protocol.operations.operation(kind) {
        return Err(DecodeError::OperationMismatch);
    }
    if draft.subject.digest_bytes() == [0; 32] {
        return Err(DecodeError::MissingSubject);
    }
    debug_assert_eq!(kind.operation_name(), draft.operation_name);
    debug_assert_eq!(draft.operation, protocol.operations.operation(kind));
    Ok(Proposal {
        kind,
        subject: draft.subject,
        protocol: protocol.identity,
    })
}

/// A protocol needs a nonzero identity and four distinct nonzero operations.
#[must_use]
pub fn is_protocol_valid(protocol: &Protocol) -> bool {
    let operations = ACTION_KINDS.map(|kind| protocol.operations.operation(kind));
    let is_complete = operations
        .iter()
        .chain(core::iter::once(&protocol.identity))
        .all(|identity| identity.digest_bytes() != [0; 32]);
    let mut sorted = operations;
    sorted.sort_unstable();
    is_complete && sorted.windows(2).all(|pair| pair[0] != pair[1])
}
