//! Pure proposal, corpus, evaluation, and promotion policy for learned memory patches.

mod comparison;
mod consolidation;
mod contracts;
mod data;
mod release;
mod training;
mod validation;

pub use comparison::evaluate;
pub use consolidation::{consolidate, validate_frozen_inputs};
pub use contracts::{
    CompilerIdentity, CorpusIdentity, FamilyIdentity, ModelIdentity, PatchError, ProposalIdentity,
    ReviewIdentity, RollbackIdentity, SnapshotIdentity,
};
pub use data::{
    AbstentionReason, ArtifactFact, BaselineKind, BufferedNote, Candidate, CandidateOperation,
    ChangedSurface, ConsolidationRequest, Corpus, CorpusDraft, CorpusExample, DatasetSplit,
    EvaluationArm, EvaluationMetrics, EvaluationPhase, EvaluationRequest, EvaluationVerdict,
    EvidenceFact, EvidenceReference, EvidenceRole, ExpectedEffect, IncidentTrajectory, ModelFamily,
    ModelRequest, OperationDraft, OperationKind, PromotionAuthorityFacts, PromotionDecision,
    PromotionDenial, PromotionPlan, PromotionRequest, ProposalAuthorityFacts, ProposalDraft,
    SemanticEvidence, TargetBinding, TargetSelector, TrustLabel, ValidationCheck,
    ValidationContext, ValidationPlan, WorkBudget,
};
pub use release::decide_promotion;
pub use training::{admit_corpus, examples_for_phase};
pub use validation::{admit_model_request, validate_proposal};
