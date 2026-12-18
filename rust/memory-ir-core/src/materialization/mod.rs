//! Typed candidate manifests and evidence-driven remediation plans.
//!
//! These contracts neither load tensors nor attest to training or promotion.
//! The shell must bind every supplied identity to observed immutable content.
//!
//! Each source dependency declares whether the weights internalized its content
//! or read it at query time. Content drift on a read-at-inference source asks for
//! re-evaluation instead of a rebuild. Routing stays blocked until a receipt
//! bound to the current sources shows no loss against explicit memory.
//!
//! A derivative is either trained, with a recipe that can run again, or a
//! gradient-free direct edit bound to its editor, transcript, probe set and
//! budget, label inputs, and edited coordinates. A direct edit is never
//! admitted with a fabricated optimizer or seed. Its remediation never plans a
//! rebuild, and a revision is admitted only against its parent edit.

mod admission;
mod maintenance;
mod model;
mod reevaluation;

pub mod build;
pub mod evaluation;
pub mod quiescence;
pub mod routing;
pub mod scalar;
pub mod training;

pub use admission::{admit_manifest, admit_revision};
pub use maintenance::{
    plan_remediation, DependencyObservation, DependencyStatus, ReevaluationPlan, RemediationAction,
    RemediationCause, RemediationContext, RemediationDecision, RemediationPlan,
};
pub use model::{
    AdapterManifest, AdapterStatus, CoordinatorBinding, Derivation, EditBinding, EditedCoordinates,
    Error, FallbackBinding, FallbackKind, ManifestDraft, ProbeBudget, RevisionError,
    SourceDependency, SourceRole, TensorBinding, TrainingBinding,
};
pub use reevaluation::{
    admit_reevaluation, BaselineRelation, ReevaluationReceipt, ReevaluationRefusal,
};

pub(super) const MAX_SOURCES: usize = 128;
