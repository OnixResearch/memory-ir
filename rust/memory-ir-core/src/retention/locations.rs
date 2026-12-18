//! Enumerated payload locations, dependents, derivatives, and lifecycle state.
//!
//! Missing or unobserved locations are represented explicitly. They block a
//! complete-deletion claim and never become a healthy default.

/// Observed class of one payload copy location.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum LocationClass {
    /// Authoritative repository storage.
    Primary,
    /// Retrieval or task cache.
    Cache,
    /// Read replica.
    Replica,
    /// Backup or snapshot store.
    Backup,
    /// Export or interchange copy.
    Export,
    /// Queued or in-flight work that can still hold the payload.
    Queue,
}

/// One enumerated payload copy location and its observation state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocationInventory {
    /// Location class.
    pub class: LocationClass,
    /// Stable identity of the concrete location.
    pub location_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact source or derived payload bytes held at this location.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether enumeration observed this location.
    pub observed: bool,
}

/// Observed invalidation state of one dependent artifact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DependentState {
    /// The dependency edge was removed and the dependent was re-derived.
    Invalidated,
    /// The dependency is recorded but invalidation is not yet observed.
    Pending,
    /// Policy approved proceeding with the dependency left unresolved.
    ApprovedUnresolved {
        /// Identity of the policy approval.
        approval: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
}

/// One dependent artifact in the invalidation closure of the payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dependent {
    /// Dependent artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Dependent artifact family.
    pub kind: neural_stream_memory_ir_contracts_core::ArtifactKind,
    /// Observed invalidation state.
    pub state: DependentState,
}

/// Observed remediation state of one parametric derivative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DerivativeState {
    /// The derivative still receives routes that can carry the payload.
    RoutingActive,
    /// Routes are fenced and the derivative is disabled without a rebuild.
    RoutingDisabled,
    /// The derivative was rebuilt from remaining admitted evidence.
    Rebuilt {
        /// Identity of the observed rebuild.
        rebuild_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
}

/// One enumerated parametric derivative of the retained payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Derivative {
    /// Derivative identity.
    pub derivative_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed remediation state.
    pub state: DerivativeState,
}

/// Distinct payload lifecycle state reached by one operation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DeletionState {
    /// Payload bytes remain available at every bound location.
    Retained,
    /// Removed from non-authoritative retrieval copies only.
    Evicted,
    /// Active use withdrawn while payload bytes remain available.
    Withdrawn,
    /// A bounded derived view replaced the payload with recorded loss.
    Projected,
    /// Payload bytes are unavailable; only the tombstone remains.
    Purged,
}

/// Non-sensitive audit record left behind by a purge or projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tombstone {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Historical content identity kept as a non-recoverable reference.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity that required the operation.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of the authority decision, when one was required.
    pub authority_decision: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Sensitive lineage root, when the caller supplies one.
    pub lineage_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}
