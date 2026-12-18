//! Pure effect plans, required remediation, and the closed decision set.
//!
//! No plan field proves that an effect occurred. Each destructive plan still
//! requires current authority and observed adapter outcomes in the shell.

/// Deterministic reason for refusing a retention request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Denial {
    /// No retention purpose was declared.
    MissingPurpose,
    /// No current time was observed, so the core cannot evaluate a schedule.
    MissingClock,
    /// No authority observation was supplied for a destructive operation.
    MissingAuthority,
    /// Current authority does not permit the requested operation.
    AuthorityDenied,
    /// Current authority expired before the requested operation.
    AuthorityExpired,
    /// The requested hold is not active for this artifact.
    UnknownHold,
}

/// One required dependent effect. No step is an observed outcome.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DependentAction {
    /// Dependent artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Required action, in the materialization remediation order.
    pub action: crate::materialization::RemediationAction,
}

/// One dependent a policy-approved remediation leaves unresolved. A purge
/// may run past it only because the approval was recorded, so the plan carries
/// both into the receipt as an unresolved item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovedDependent {
    /// Dependent artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Identity of the recorded policy approval.
    pub approval: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Required remediation before any destructive effect may run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingRemediation {
    /// Artifact whose purge is blocked.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Dependent artifacts that must be invalidated first.
    pub dependents: alloc::vec::Vec<DependentAction>,
    /// Derivatives that must be fenced, disabled, and rebuilt.
    pub derivatives: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Recorded disposition of one derivative, carried into a receipt.
///
/// No variant is an unlearning claim. Disablement and rebuild are recorded
/// separately from anything the derivative may have learned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DerivativeDisposition {
    /// The derivative was rebuilt from remaining admitted evidence.
    Rebuilt {
        /// Identity of the observed rebuild.
        rebuild_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// The derivative stopped receiving routes without an admitted rebuild.
    RoutingDisabledOnly,
    /// The derivative still receives routes and was left unresolved by policy.
    RoutingUnresolved,
}

/// One planned derivative operation with its recorded disposition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DerivativePlan {
    /// Derivative identity.
    pub derivative_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Recorded disposition for the later receipt.
    pub disposition: DerivativeDisposition,
}

/// Planned operation for one enumerated location.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocationAction {
    /// Remove one non-authoritative copy without deleting repository payload.
    Evict,
    /// Make payload bytes unavailable at this location.
    Purge,
}

/// One planned location operation with its enumeration state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocationPlan {
    /// Location class.
    pub class: super::locations::LocationClass,
    /// Concrete location identity.
    pub location_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact payload to remove at this location; may be a derivative.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Planned operation.
    pub action: LocationAction,
    /// Whether enumeration observed this location.
    pub observed: bool,
}

/// Pure deletion plan. No field proves that any effect occurred.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurgePlan {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Content identity of the payload selected for deletion.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority decision identity, when the plan required current authority.
    pub authority_decision: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Distinct lifecycle state this plan reaches.
    pub state: super::locations::DeletionState,
    /// Dependent actions that must precede any destructive effect.
    pub dependents: alloc::vec::Vec<DependentAction>,
    /// Dependents left unresolved by a recorded policy approval, in artifact
    /// order. Always empty for a cache eviction, which consults no dependent.
    pub approved_dependents: alloc::vec::Vec<ApprovedDependent>,
    /// Enumerated location operations.
    pub locations: alloc::vec::Vec<LocationPlan>,
    /// Derivative dispositions carried into the receipt.
    pub derivatives: alloc::vec::Vec<DerivativePlan>,
    /// Holds released by current authority in this decision.
    pub released_holds: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Non-sensitive audit record, when the operation leaves one.
    pub tombstone: Option<super::locations::Tombstone>,
    /// Whether enumeration was independently complete and every location this
    /// plan reaches was observed. A whole-payload purge additionally requires
    /// every required source and derivative copy to have an observed location
    /// and the source to have an observed primary location. This remains a
    /// plan, not deletion evidence.
    pub is_inventory_complete: bool,
}

/// Bounded plan for a withdrawal that keeps payload bytes available.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalPlan {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Next publication status.
    pub next_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Holds released by current authority in this decision.
    pub released_holds: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Bounded plan for a redacted projection with recorded information loss.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionPlan {
    /// Artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Source payload content identity to be replaced.
    pub source_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Always true: a bounded projection records information loss.
    pub information_loss: bool,
    /// Always true: the replacement must pass evidence admission again.
    pub requires_admission: bool,
    /// Non-sensitive audit record left behind by the projection.
    pub tombstone: super::locations::Tombstone,
}

/// Closed deterministic outcome of one retention evaluation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Keep the payload available and plan no effect.
    Retain,
    /// Withdraw active eligibility while retaining payload bytes.
    Withdraw(alloc::boxed::Box<WithdrawalPlan>),
    /// Replace the payload with a bounded redacted projection.
    Redact(alloc::boxed::Box<ProjectionPlan>),
    /// Make payload bytes unavailable through the enumerated locations.
    PurgePlan(alloc::boxed::Box<PurgePlan>),
    /// Refuse the request under explicit policy or authority facts.
    Deny(Denial),
    /// Block every destructive effect until dependents are remediated.
    RemediationRequired(alloc::boxed::Box<PendingRemediation>),
}
