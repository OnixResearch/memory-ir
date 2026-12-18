/// Application-owned field class that a query can request.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Field {
    /// Stable artifact and content identities.
    Identity,
    /// Family, status, scope, and time metadata.
    Metadata,
    /// Canonical payload content.
    Content,
    /// Evidence and derivation links.
    Provenance,
    /// Source authority metadata.
    Authority,
}

/// Explicit current query-authority facts supplied by a shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Exact external authority decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Principal named by the authority decision.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether repository query is permitted.
    pub can_read: bool,
    /// Exact scopes permitted by the decision.
    pub allowed_scopes:
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    /// Maximum sensitivity permitted by the decision.
    pub sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Field classes permitted by the decision.
    pub allowed_fields: alloc::vec::Vec<Field>,
    /// Time at which the decision was observed.
    pub observed_at: i64,
    /// Exclusive authority expiry.
    pub valid_until: i64,
}

/// Query filters with one content identity over their complete canonical form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Filters {
    /// Content identity of all filter values.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Eligible artifact families.
    pub families:
        alloc::vec::Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily>,
    /// Exact application scope.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Requested world-valid time window.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// Eligible lifecycle states.
    pub statuses: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ArtifactStatus>,
    /// Maximum sensitivity requested by the caller.
    pub sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Field classes requested in each result.
    pub fields: alloc::vec::Vec<Field>,
}

/// Integer query limits supplied by the caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    /// Maximum candidates in one page.
    pub page_items: u16,
    /// Maximum eligible candidates considered for the complete query.
    pub total_items: u32,
}

/// Bound state required to resume one immutable snapshot query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Continuation {
    /// Caller-verified identity of the complete continuation.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable repository epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete filter identity.
    pub filters_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering contract identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content identity at the prior page boundary.
    pub last_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Artifact identity at the prior page boundary.
    pub last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
}

/// Complete explicit request passed to the functional core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Content identity of the repository contract and namespace.
    pub repository_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact immutable epoch to query.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Authenticated principal identity.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current external authority facts.
    pub authority: AuthorityFacts,
    /// Content-bound filters.
    pub filters: Filters,
    /// Integer page and total limits.
    pub bounds: Bounds,
    /// Reviewed policy identity expected by the caller.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Optional snapshot continuation.
    pub continuation: Option<Continuation>,
    /// Explicit current time. The core never reads a clock.
    pub current_time: Option<i64>,
}

/// Untrusted experience-recall proposal that can only narrow a shell query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecallProposal {
    /// Scope proposed by the caller or model.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// Sensitivity ceiling proposed by the caller or model.
    pub sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Field classes proposed by the caller or model.
    pub fields: alloc::vec::Vec<Field>,
}

/// Reviewed deterministic query policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Content identity of the reviewed policy.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering contract identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum requested families.
    pub max_families: u16,
    /// Maximum requested statuses.
    pub max_statuses: u16,
    /// Maximum requested fields.
    pub max_fields: u16,
    /// Maximum scopes in an authority fact.
    pub max_authority_scopes: u16,
    /// Maximum page size.
    pub max_page_items: u16,
    /// Maximum total eligible candidates.
    pub max_total_items: u32,
    /// Maximum records accepted from one bounded adapter scan.
    pub max_scan_items: u32,
}

/// Validated pure plan. It contains no storage or index value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Repository identity.
    pub repository_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable snapshot epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Authenticated principal identity.
    pub principal_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External authority decision identity.
    pub authority_decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Validated filters.
    pub filters: Filters,
    /// Validated integer limits.
    pub bounds: Bounds,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Optional validated prior boundary.
    pub continuation: Option<Continuation>,
    /// Maximum records accepted from an adapter.
    pub max_scan_items: u32,
}

/// Metadata for one record in the authoritative epoch scan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Stable artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Canonical content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact payload family.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Application scope.
    pub scope: neural_stream_memory_ir_contracts_core::contracts::DomainText,
    /// World-valid interval.
    pub valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    /// Lifecycle status.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Record sensitivity.
    pub sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
    /// Field classes available from this adapter.
    pub available_fields: alloc::vec::Vec<Field>,
}

/// Deterministic exclusion reason for one scanned record.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ExclusionReason {
    /// Family is outside the requested set.
    Family,
    /// Scope differs from the requested scope.
    Scope,
    /// Valid-time intervals do not overlap.
    Time,
    /// Lifecycle status is not requested.
    Status,
    /// Record sensitivity exceeds the requested ceiling.
    Sensitivity,
    /// The adapter cannot provide all authorized requested fields.
    FieldUnavailable,
    /// Record is at or before a prior continuation boundary.
    PriorBoundary,
}

/// One excluded record and its deterministic reason.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exclusion {
    /// Excluded artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// First ordered exclusion reason.
    pub reason: ExclusionReason,
}

/// Content-bound draft for the next page boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContinuationDraft {
    /// Immutable snapshot epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete filters identity.
    pub filters_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Last returned content identity.
    pub last_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Last returned artifact identity.
    pub last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
}

/// Deterministic page selected from explicit adapter records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    /// Plan binding used for this result.
    pub binding: Binding,
    /// Stable ordered result records.
    pub records: alloc::vec::Vec<Record>,
    /// Explicit exclusions from the bounded scan.
    pub exclusions: alloc::vec::Vec<Exclusion>,
    /// Number of eligible records before page truncation.
    pub eligible_items: u32,
    /// Whether a page or total bound truncated eligible candidates.
    pub truncated: bool,
    /// Whether every eligible record fit within total and page bounds.
    pub complete: bool,
    /// Next boundary when another page is available.
    pub continuation: Option<ContinuationDraft>,
}

/// Epoch, policy, filters, ordering, and boundary binding for scans and caches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    /// Immutable snapshot epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete filters identity.
    pub filters_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable ordering identity.
    pub ordering_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Prior boundary content identity, when any.
    pub boundary_content_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Prior boundary artifact identity, when any.
    pub boundary_artifact_id: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
}

impl Binding {
    /// Build the exact accelerator binding for a validated plan.
    #[must_use]
    pub fn from_plan(plan: &Plan) -> Self {
        Self {
            epoch: plan.epoch,
            policy_identity: plan.policy_identity,
            filters_identity: plan.filters.identity,
            ordering_identity: plan.ordering_identity,
            boundary_content_identity: plan
                .continuation
                .as_ref()
                .map(|value| value.last_content_identity),
            boundary_artifact_id: plan
                .continuation
                .as_ref()
                .map(|value| value.last_artifact_id.clone()),
        }
    }
}
