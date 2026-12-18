/// Explicit inputs for an epoch-bound query-to-image read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Required immutable repository epoch; absence never selects the active pointer.
    pub epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    /// Accepted typed query request, including principal, current authority,
    /// valid-time, scope, sensitivity, status, and integer query bounds.
    pub query: neural_stream_memory_ir_query_core::query::Request,
    /// Reviewed query policy.
    pub query_policy: neural_stream_memory_ir_query_core::query::Policy,
    /// Record-time cutoff for the requested snapshot, explicitly supplied by the caller.
    pub as_of_record_time: i64,
    /// Accepted typed task-image request, including candidates in exact query-page
    /// order, conflict, lifecycle, dependency, provenance, authority, and budget.
    pub image: neural_stream_memory_ir_image_core::image::Request,
    /// Reviewed task-image policy.
    pub image_policy: neural_stream_memory_ir_image_core::image::Policy,
}

/// Validated pre-query input; no port has been called while constructing it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prepared {
    pub(super) query_plan: neural_stream_memory_ir_query_core::query::Plan,
    pub(super) image: neural_stream_memory_ir_image_core::image::Request,
    pub(super) image_policy: neural_stream_memory_ir_image_core::image::Policy,
    pub(super) as_of_record_time: i64,
}

impl Prepared {
    /// Validated query plan to pass to the application-owned query operation.
    #[must_use]
    pub const fn query_plan(&self) -> &neural_stream_memory_ir_query_core::query::Plan {
        &self.query_plan
    }
}

/// Audit-only pure read plan; it is not a principal-facing disclosure or a
/// claim of complete source coverage, even when a query page is complete.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Bound immutable epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Explicit record-time cutoff.
    pub as_of_record_time: i64,
    /// Bound world-valid time filter.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// Bound authoritative query plan.
    pub query: neural_stream_memory_ir_query_core::query::Plan,
    /// Exact query exclusions; only authorized audit may inspect these identities.
    pub query_exclusions: alloc::vec::Vec<neural_stream_memory_ir_query_core::query::Exclusion>,
    /// Exact authorized page records retained for bounded source-span inspection.
    pub query_records: alloc::vec::Vec<neural_stream_memory_ir_query_core::query::Record>,
    /// Dependency edges for image-selected artifacts, retained for chronological cuts.
    pub selected_dependencies: alloc::vec::Vec<(
        neural_stream_memory_ir_contracts_core::ArtifactId,
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
    )>,
    /// Whether the query result was truncated.
    pub query_truncated: bool,
    /// Whether the complete bounded query fit in the page.
    pub query_complete: bool,
    /// Dependency-safe, ephemeral task-image plan with its own exclusions.
    pub image: neural_stream_memory_ir_image_core::image::Plan,
}

/// Fail-closed boundary error before or after the authorized query operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Caller did not supply an exact nonzero epoch.
    MissingEpoch,
    /// Explicit epoch and typed query epoch disagree.
    EpochMismatch,
    /// Query admission rejected the policy, time, or authority.
    Query(neural_stream_memory_ir_query_core::query::Error),
    /// Image admission rejected the policy, time, authority, or candidates.
    Image(neural_stream_memory_ir_image_core::image::Error),
    /// Record time, principal, scope, authority, or sensitivity facts disagree.
    BoundaryMismatch,
    /// Returned page is not bound to the validated query plan, or its state,
    /// counts, scan bound, prior boundary or exclusions are inconsistent.
    PageMismatch,
    /// Page and task-image candidates disagree or contain duplicates.
    CandidateMismatch,
}
