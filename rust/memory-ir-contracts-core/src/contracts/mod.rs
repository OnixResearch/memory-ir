mod error;
mod families;
mod invariants;
mod lineage;
mod model;
mod policy;

pub use error::PayloadError;
pub use families::{
    admit_activation, admit_candidate_claim, admit_conflict, admit_episode, admit_evidence,
    admit_hypothesis, admit_latent_encoding, admit_parametric_patch, admit_symbolic_rule,
    admit_task_image, admit_training_request, admit_training_set, admit_typed_skill,
    admit_verified_claim, require_payload_family, ActivationPayload, CandidateClaimPayload,
    ConflictPayload, EpisodePayload, EvidencePayload, HypothesisPayload, LatentEncodingPayload,
    MemoryPayload, ParametricPatchPayload, PayloadDraft, SymbolicRulePayload, TaskImagePayload,
    TrainingRequestPayload, TrainingSetPayload, TypedSkillPayload, VerifiedClaimPayload,
};
pub use lineage::{plan_payload_migration, MigrationPlan, MigrationRequest};
pub use model::{
    validate_reference_resolution, ArtifactFamily, ArtifactReference, DomainText,
    EvidenceRecordKind, ReferenceObservation, ReferenceRole,
};
pub use policy::{
    CompatibilityDecision, CompatibilityOperation, CompatibilityPolicy, CompatibilityRejection,
    CompatibilityRequest, VersionRule,
};

/// Initial payload schema generation.
pub const PAYLOAD_SCHEMA_VERSION: u16 = 1;
