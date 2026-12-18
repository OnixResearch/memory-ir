pub(super) fn with_participant(
    mut participants: alloc::vec::Vec<super::MemoryRole>,
    role: super::MemoryRole,
) -> alloc::vec::Vec<super::MemoryRole> {
    if !participants.contains(&role) {
        participants.push(role);
    }
    participants
}

pub(crate) struct RouteShape {
    pub from: super::MemoryRole,
    pub to: super::MemoryRole,
    pub kind: super::MessageKind,
    pub protected: bool,
}

pub(super) const MEMORY_PUBLICATION: [RouteShape; 4] = [
    shape(
        super::MemoryRole::Compiler,
        super::MemoryRole::Authority,
        super::MessageKind::PublicationProposal,
        false,
    ),
    shape(
        super::MemoryRole::Authority,
        super::MemoryRole::Repository,
        super::MessageKind::PublicationDecision,
        false,
    ),
    shape(
        super::MemoryRole::Repository,
        super::MemoryRole::Publisher,
        super::MessageKind::PublicationCommit,
        true,
    ),
    shape(
        super::MemoryRole::Publisher,
        super::MemoryRole::Compiler,
        super::MessageKind::PublicationReceipt,
        false,
    ),
];
pub(super) const TOOL_EFFECT: [RouteShape; 4] = [
    shape(
        super::MemoryRole::Requester,
        super::MemoryRole::Authority,
        super::MessageKind::ToolRequest,
        false,
    ),
    shape(
        super::MemoryRole::Authority,
        super::MemoryRole::Executor,
        super::MessageKind::ToolDecision,
        true,
    ),
    shape(
        super::MemoryRole::Executor,
        super::MemoryRole::Observer,
        super::MessageKind::ToolObservation,
        false,
    ),
    shape(
        super::MemoryRole::Observer,
        super::MemoryRole::Requester,
        super::MessageKind::ToolReceipt,
        false,
    ),
];
pub(super) const CANDIDATE_PROMOTION: [RouteShape; 4] = [
    shape(
        super::MemoryRole::Proposer,
        super::MemoryRole::Evaluator,
        super::MessageKind::CandidateProposal,
        false,
    ),
    shape(
        super::MemoryRole::Evaluator,
        super::MemoryRole::Authority,
        super::MessageKind::CandidateEvaluation,
        false,
    ),
    shape(
        super::MemoryRole::Authority,
        super::MemoryRole::Promoter,
        super::MessageKind::PromotionDecision,
        true,
    ),
    shape(
        super::MemoryRole::Promoter,
        super::MemoryRole::Proposer,
        super::MessageKind::PromotionReceipt,
        false,
    ),
];
pub(super) const EVIDENCE_INVALIDATION: [RouteShape; 4] = [
    shape(
        super::MemoryRole::Detector,
        super::MemoryRole::Repository,
        super::MessageKind::InvalidationTrigger,
        false,
    ),
    shape(
        super::MemoryRole::Repository,
        super::MemoryRole::Authority,
        super::MessageKind::InvalidationPlan,
        false,
    ),
    shape(
        super::MemoryRole::Authority,
        super::MemoryRole::Compiler,
        super::MessageKind::InvalidationDecision,
        true,
    ),
    shape(
        super::MemoryRole::Compiler,
        super::MemoryRole::Detector,
        super::MessageKind::InvalidationReceipt,
        false,
    ),
];

const fn shape(
    from: super::MemoryRole,
    to: super::MemoryRole,
    kind: super::MessageKind,
    protected: bool,
) -> RouteShape {
    RouteShape {
        from,
        to,
        kind,
        protected,
    }
}
