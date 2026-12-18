pub(super) const MAX_OPERATIONS: usize = 32;
pub(super) const MAX_INPUTS: usize = 128;
pub(super) const SCORE_SCALE: u32 = 1_000_000;

mod authority;
mod examples;
mod outcomes;
mod schema;
mod state;

pub use authority::{
    PromotionAuthorityFacts, PromotionDecision, PromotionDenial, PromotionPlan, PromotionRequest,
};
pub use examples::{
    Corpus, CorpusDraft, CorpusExample, DatasetSplit, IncidentTrajectory, TrustLabel,
};
pub use outcomes::{
    BaselineKind, EvaluationArm, EvaluationMetrics, EvaluationPhase, EvaluationRequest,
    EvaluationVerdict, WorkBudget,
};
pub use schema::{
    AbstentionReason, ChangedSurface, EvidenceReference, EvidenceRole, ExpectedEffect, ModelFamily,
    OperationDraft, OperationKind, ProposalDraft, SemanticEvidence, TargetSelector,
};
pub use state::{
    ArtifactFact, BufferedNote, Candidate, CandidateOperation, ConsolidationRequest, EvidenceFact,
    ModelRequest, ProposalAuthorityFacts, TargetBinding, ValidationCheck, ValidationContext,
    ValidationPlan,
};
