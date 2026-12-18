/// One exact retained source used by a parameter derivative.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceDependency {
    /// Repository artifact identity, independent of its content identity.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact source content the derivative was built and verified against.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the weights encode this content or read it at query time.
    pub role: SourceRole,
}

/// How a parameter derivative depends on one retained source.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SourceRole {
    /// The content was trained into the weights, so any content change taints
    /// them and requires a rebuild.
    #[default]
    Internalized,
    /// The harness reads the source at query time and the derivative learned how
    /// to use it. A content change requires re-evaluation, not a rebuild; it
    /// never skips the re-evaluation.
    ReadAtInference,
}

/// Complete identities of the training recipe, not proof of execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrainingBinding {
    /// Exact semantic inputs including labels and their admission policy.
    pub semantic_inputs: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact training implementation.
    pub code: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Optimizer implementation and configuration.
    pub optimizer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen randomness and seed policy.
    pub seed_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Declared forward-pass and code-run limits of one direct-edit session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProbeBudget {
    /// Most forward passes the editor could run on the probe set.
    pub forward_passes: u64,
    /// Most code executions the editor could run against the weights.
    pub code_runs: u64,
}

/// Exact tensor coordinates a direct edit changed, with their sparsity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EditedCoordinates {
    /// Identity of the exact changed coordinate set, so a sparse edit is
    /// distinguishable from a dense one of the same tensors.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Parameters of the edited tensors that are nonzero after the edit.
    pub nonzero_count: u64,
    /// Total parameters of the edited tensors.
    pub total_count: u64,
}

/// Complete identities of a gradient-free direct weight edit, not proof it ran.
///
/// An edit depends on its editor, transcript, probe set and budget, and any
/// labels it saw, not on an optimizer and seed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditBinding {
    /// Editing model or tool identity and configuration.
    pub editor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact edit session, including code run against the weights.
    pub transcript: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Internalized source holding the inputs the editor could run forward
    /// passes on.
    pub probe_set: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Internalized source holding the labels or evaluation outcomes the editor
    /// saw, separate from the probe set. `None` declares that it saw none.
    pub label_inputs: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
    /// Declared forward-pass and code-run limits.
    pub probe_budget: ProbeBudget,
    /// Exact changed coordinates.
    pub edited_coordinates: EditedCoordinates,
    /// The direct-edit manifest this edit revised. A revision is admitted only
    /// against that parent, through `admit_revision`.
    pub parent: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// How the parameter derivative was produced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Derivation {
    /// Gradient training with a recipe that can be run again.
    Trained(TrainingBinding),
    /// Gradient-free direct weight edit. It cannot be reproduced by running it
    /// again, so remediation never plans a rebuild for it.
    DirectEdit(EditBinding),
}

/// Reference to shell-owned tensor bytes. No tensor enters this API.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TensorBinding {
    /// Identity of the complete tensor delta bytes.
    pub delta: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact tensor format, shapes, dtypes, and interpretation contract.
    pub format: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected byte count, checked by the storage adapter before loading.
    pub bytes: u64,
}

/// Deterministic path available without the parameter derivative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FallbackKind {
    /// Use admitted explicit memory.
    ExplicitMemory,
    /// Use the exact immutable base model behavior.
    ImmutableBase,
}

/// Exact fallback and its disable-path verification evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FallbackBinding {
    /// Type of fallback behavior.
    pub kind: FallbackKind,
    /// Exact fallback implementation and configuration, never the manifest
    /// itself or the direct edit it revises.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Bound test report for omission of the disabled adapter.
    pub disable_verification: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Additional bindings required by a learned memory coordinator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoordinatorBinding {
    /// Exact proposal-only action protocol.
    pub action_protocol: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact immutable repository epoch used by the coordinator.
    pub repository_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Candidate manifest supplied by an inbound adapter.
///
/// The identity binds canonical bytes outside this core. Structural admission
/// alone does not establish that those bytes exist or that a receipt is true.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManifestDraft {
    /// Exact identity of this immutable manifest.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact immutable base model.
    pub base_model: crate::patch::ModelIdentity,
    /// Complete retained training-example set.
    pub evidence_set: crate::patch::CorpusIdentity,
    /// Exact source dependencies, not merely a count or summary.
    pub sources: alloc::vec::Vec<SourceDependency>,
    /// Complete training recipe or direct-edit session.
    pub derivation: Derivation,
    /// Shell-owned tensor attachment.
    pub tensor: TensorBinding,
    /// Compiler contract used for materialization.
    pub compiler: crate::patch::CompilerIdentity,
    /// Materialization and admission policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact verification report; its identity does not imply that it passed.
    pub verification_report: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact task and routing scope.
    pub task_scope: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Required deterministic fallback.
    pub fallback: FallbackBinding,
    /// Present only for a learned runtime memory coordinator.
    pub coordinator: Option<CoordinatorBinding>,
}

/// Structurally admitted candidate with immutable, complete bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterManifest(pub(super) ManifestDraft);

impl AdapterManifest {
    /// Inspect the immutable bindings. This grants no execution authority.
    #[must_use]
    pub const fn bindings(&self) -> &ManifestDraft {
        &self.0
    }
}

/// Distinct lifecycle labels for later observed execution receipts.
///
/// A manifest has no implicit lifecycle label. In particular, admission does
/// not produce `TrainedUnverified`, `Verified`, or `Promoted` evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdapterStatus {
    /// Work was planned, with no observed training effect.
    Planned,
    /// Training was observed, but verification did not complete.
    TrainedUnverified,
    /// Verification was observed, with no promotion claim.
    Verified,
    /// External promotion was observed.
    Promoted,
    /// Adapter disablement was observed.
    Disabled,
    /// A dependency is no longer admissible.
    Tainted,
    /// Rebuild was observed, but new verification and promotion remain due.
    RebuiltUnverified,
}

/// Deterministic manifest or remediation input rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A required caller-supplied identity is absent.
    MissingIdentity(&'static str),
    /// The dependency collection is empty or exceeds its bound.
    InvalidSourceCount,
    /// Two source bindings name the same artifact.
    DuplicateSource,
    /// The tensor byte count is empty.
    EmptyTensor,
    /// Snapshot observations are duplicated or exceed their bound.
    InvalidObservationSet,
    /// A supplied observation names an artifact outside the manifest.
    UnexpectedObservation,
    /// A direct edit declares a zero forward-pass or code-run limit.
    EmptyProbeBudget,
    /// Edited coordinates claim no parameters, or more nonzero parameters than
    /// parameters.
    InvalidCoordinateCounts,
    /// The probe set names no source dependency of the manifest.
    UnboundProbeSet,
    /// The label inputs name no source dependency of the manifest.
    UnboundLabelInputs,
    /// The label inputs name the probe set; labelled feedback and unlabelled
    /// forward passes are different dependencies.
    LabelsShareProbeSet,
    /// A probe-set or label source is declared read-at-inference, so its drift
    /// would not disable the edit.
    EditInputReadAtInference,
    /// A revised direct edit was submitted without its parent manifest.
    UnverifiedRevision,
    /// A revised direct edit does not extend its parent.
    Revision(RevisionError),
    /// The fallback names this manifest itself, or the direct edit a revision
    /// revises, so omitting the adapter would still run an adapter.
    FallbackIsManifest,
}

/// Why a direct edit cannot be admitted as a revision of a parent manifest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevisionError {
    /// The parent manifest is not a direct edit.
    ParentNotEdit,
    /// The draft is not a direct edit naming this parent, or names itself.
    ParentMismatch,
    /// The revision edits another base model.
    BaseModelMismatch,
    /// The revision reuses its parent's edit transcript.
    TranscriptReused,
    /// The revision drops or changes one of its parent's sources.
    ParentSourceDropped,
}
