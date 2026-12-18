/// Semantic use of one linker candidate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Use {
    /// Uncertain claim retained in the Belief view.
    Belief,
    /// Reusable evidence, episode, rule, or skill retained in Experience.
    Experience,
    /// Exact constraint that overrides a contradictory parametric prior.
    Constraint,
    /// Parametric prior eligible only when no exact constraint overrides it.
    Parametric,
}

/// Conflict state supplied for one candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictState {
    /// No conflict applies.
    None,
    /// Conflict was resolved by current policy.
    Resolved,
    /// Conflict remains open or abstained.
    Unresolved,
}

/// Explicit current linker authority supplied by a shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Exact external decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Principal named by the decision.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether image linking is permitted.
    pub can_link: bool,
    /// Exact permitted scopes.
    pub allowed_scopes:
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    /// Maximum permitted sensitivity.
    pub sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Time at which the decision was observed.
    pub observed_at: i64,
    /// Exclusive expiry.
    pub valid_until: i64,
}

/// One explicit pending session-state item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgressItem {
    /// Stable session-local identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Bounded state text.
    pub state: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Whether the item is complete.
    pub complete: bool,
    /// Distinct provenance identities for the session observation.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Task and session state supplied to the linker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskState {
    /// Task identity.
    pub task_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current session-state identity.
    pub state_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact task scope.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Pending session progress. It is not canonical evidence.
    pub progress: alloc::vec::Vec<ProgressItem>,
}

/// One typed linker candidate from an authorized repository query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// Stable artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Canonical content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Payload family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Task scope.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// World-valid interval.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// Current lifecycle status.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Candidate sensitivity.
    pub sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Conflict state supplied by current policy.
    pub conflict: ConflictState,
    /// Whether current artifact authority permits use.
    pub use_authorized: bool,
    /// Policy-facing semantic use.
    pub use_class: Use,
    /// Topic identity used for exact-over-parametric precedence.
    pub topic_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit deterministic relevance score.
    pub relevance_ppm: u32,
    /// Integer context cost.
    pub context_tokens: u32,
    /// Artifact dependencies that must be selected first.
    pub dependencies: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
    /// Immutable evidence and derivation provenance.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Explicit integer linker budget.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Budget {
    /// Maximum selected artifacts.
    pub artifact_items: u16,
    /// Maximum total context tokens.
    pub context_tokens: u32,
    /// Maximum Belief entries.
    pub belief_items: u16,
    /// Maximum Experience entries.
    pub experience_items: u16,
    /// Maximum Progress entries copied from session state, lowest identities
    /// first.
    pub progress_items: u16,
}

/// Reviewed deterministic linker policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Exact policy identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable content-identity tie contract.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum candidates supplied in one request.
    pub max_candidates: u16,
    /// Maximum authority scopes.
    pub max_authority_scopes: u16,
    /// Maximum dependencies per candidate.
    pub max_dependencies: u16,
    /// Maximum provenance identities per candidate or Progress item.
    pub max_provenance: u16,
    /// Minimum deterministic relevance score.
    pub minimum_relevance_ppm: u32,
    /// Whether Belief, Progress, and Experience projections are requested.
    pub derive_views: bool,
}

/// Complete explicit linker request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Task and session state.
    pub task: TaskState,
    /// Authenticated principal identity.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority facts.
    pub authority: AuthorityFacts,
    /// Explicit current time.
    pub current_time: Option<i64>,
    /// Candidate artifacts from one query result.
    pub candidates: alloc::vec::Vec<Candidate>,
    /// Integer image budget.
    pub budget: Budget,
    /// Reviewed policy identity expected by the caller.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Why a candidate did not enter the selected image.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ExclusionReason {
    /// Lifecycle status is not active.
    Status,
    /// Candidate is outside the task valid time.
    Time,
    /// Scope differs from the task scope.
    Scope,
    /// Current conflict remains unresolved.
    Conflict,
    /// Current artifact or principal authority denies use.
    Authority,
    /// Candidate sensitivity exceeds authority.
    Sensitivity,
    /// Candidate relevance is below policy.
    Relevance,
    /// Exact knowledge overrides this parametric prior.
    ExactOverride,
    /// A required dependency is absent or ineligible.
    UnmetDependency,
    /// Artifact or view budget could not include this candidate.
    Budget,
}

/// One explicitly excluded candidate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exclusion {
    /// Excluded artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Deterministic first exclusion reason.
    pub reason: ExclusionReason,
}

/// One selected artifact and retained provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selected {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Canonical content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Policy-facing use.
    pub use_class: Use,
    /// Context cost charged to the image.
    pub context_tokens: u32,
    /// Retained provenance identities, in identity order.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Distinct non-canonical policy-facing views.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Views {
    /// Selected uncertain claims and their provenance.
    pub belief: alloc::vec::Vec<Selected>,
    /// Session-local state that remains outside canonical memory: at most
    /// `progress_items` Progress items, those with the lowest identities, in
    /// identity order, whatever order the session listed them in, each with
    /// its provenance identities in identity order.
    pub progress: alloc::vec::Vec<ProgressItem>,
    /// Selected reusable artifacts and their provenance.
    pub experience: alloc::vec::Vec<Selected>,
    /// Number of session Progress items excluded by the view budget.
    pub progress_excluded_items: u32,
    /// Always false: views are not canonical stores.
    pub canonical: bool,
    /// Always false: views grant no authority.
    pub authority_source: bool,
}

/// Deterministic ephemeral task-memory image plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Task identity.
    pub task_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Session state identity.
    pub state_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Principal identity.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority decision identity.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Linker policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Selected artifacts in dependency-safe order.
    pub selected: alloc::vec::Vec<Selected>,
    /// Every excluded candidate and reason.
    pub exclusions: alloc::vec::Vec<Exclusion>,
    /// Derived non-canonical views.
    pub views: Views,
    /// Total context tokens charged.
    pub context_tokens: u32,
    /// Always true: the image is not a durable repository epoch.
    pub ephemeral: bool,
    /// Always false: the plan grants no effect authority.
    pub effect_authority: bool,
}
