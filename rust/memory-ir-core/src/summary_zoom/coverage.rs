//! Bounded read-time hierarchy plans; structural groups are never summaries.
mod planning;
mod preflight;
mod validation;
pub mod zoom;
pub use planning::{complete, plan};
pub use preflight::{prepare, Prepared};
pub use validation::{bind_candidate, validate_manifest, validate_nodes};

/// Integer limits independent of the accepted image's stronger artifact budget.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    /// Maximum grouping levels (zero leaves the raw spans ungrouped).
    pub depth_count: u16,
    /// Maximum children of one proposed group.
    pub fanout_count: u16,
    /// Maximum included raw spans.
    pub leaf_count: u16,
    /// Maximum image context tokens permitted by this read.
    pub context_tokens: u32,
    /// Maximum inspected page records plus selected source attempts and groups.
    pub total_work_count: u32,
}

/// A source span independently verified by the shell, or unavailable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Input {
    /// Exact query artifact.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Verified immutable source span; absence cannot become coverage.
    pub leaf: Option<super::RawLeaf>,
}

/// Audit-only accounting for a source not covered by this hierarchy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    /// Query excluded the record before image admission.
    Query,
    /// The accepted task image excluded the record.
    Image,
    /// Fresh source/admission observations did not yield a verified span.
    Unavailable,
    /// A declared integer limit prevented inclusion.
    Truncated,
}

/// Restricted audit entry, never serialized into a principal response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exclusion {
    /// Exact excluded artifact ID.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// First rejection reason.
    pub reason: Reason,
    /// Authoritatively observed chronology, absent for filtered/hidden records.
    pub chronology: Option<i64>,
}

/// Index into this plan's node sequence (not a persistent candidate identity).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Node {
    /// Ordered direct child indices. Empty only for a raw leaf.
    pub children: alloc::vec::Vec<u32>,
    /// Exact raw identity for a leaf; groups have no content identity.
    pub leaf: Option<super::RawLeaf>,
    /// Exact minimum descendant chronology.
    pub from: i64,
    /// Exact maximum descendant chronology.
    pub until: i64,
}

/// Restricted read-time projection, never a model-derived candidate or effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// Bound repository epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact principal of the accepted read, restricted to this audit plan.
    pub principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity of the accepted read.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority decision of the accepted read.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Nodes in postorder, with only admitted spans as leaves.
    pub nodes: alloc::vec::Vec<Node>,
    /// Top-level node indices in stable chronological order.
    pub roots: alloc::vec::Vec<u32>,
    /// Exact per-source exclusion IDs and reasons for privileged audit.
    pub exclusions: alloc::vec::Vec<Exclusion>,
    /// Query did not account for the entire requested interval.
    pub query_truncated: bool,
    /// Declared work or leaf limit left known eligible inputs uncovered.
    pub truncated: bool,
    /// Actual bounded work charged by this projection.
    pub work_count: u32,
}

/// Principal visibility signal; the shell returns independently admitted spans.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Visibility {
    /// No independently admitted complete view is available.
    Unavailable,
    /// An independently admitted complete projection exists in the restricted plan.
    Available,
}

/// Invalid caller input or incorrect claimed descendant coverage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// An integer limit cannot describe a bounded hierarchy.
    Bounds,
    /// A supplied span or base read-plan fact is missing, duplicated, altered,
    /// or out of query order.
    Input,
    /// An image-selected dependency is absent from covered descendants, or an
    /// artifact's dependency row is repeated.
    Dependency,
    /// A proposed node omits, duplicates, or invents a descendant, a leaf
    /// names an absent child or source or an empty byte span, or a candidate
    /// is structurally invalid or does not match the group it would occupy.
    Coverage,
}

/// A single coarse decision. Callers MUST NOT expose the restricted plan.
/// A plan whose nodes [`validate_nodes`] refuses, with a group interval that
/// contains a located exclusion, or with one child named by two leaves, is
/// never available: [`validate_manifest`] refuses each of these too.
#[must_use]
pub fn visibility(plan: &Plan) -> Visibility {
    if plan.roots.is_empty()
        || plan.query_truncated
        || plan.truncated
        || validation::validate_plan(&plan.nodes, &plan.roots, &plan.exclusions).is_err()
    {
        Visibility::Unavailable
    } else {
        Visibility::Available
    }
}
