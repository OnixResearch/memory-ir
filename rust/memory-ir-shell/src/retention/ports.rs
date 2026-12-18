//! Shell-owned retention ports and observed adapter results.
//!
//! Ports return observations only. A port failure can leave an unknown
//! outcome, so the shell never converts one into a successful deletion.

/// Exact subject of one routing fence or disablement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Subject {
    /// Stable subject label: a class prefix plus identity text.
    pub label: String,
    /// Authority decision that must still be current at the effect boundary.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Observed routing fence for one dependent or derivative.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FenceObservation {
    /// Subject label the adapter fenced.
    pub label: String,
    /// Exact fence record identity. The all-zero absent identity names no
    /// record, so the fence is recorded as unobserved.
    pub fence_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact adapter identity. An empty identity names no adapter, so the
    /// fence is recorded as unobserved.
    pub adapter_identity: String,
    /// Whether the adapter observed durable route closure.
    pub is_fenced: bool,
}

/// Observed disablement of one subject after its routing fence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisableObservation {
    /// Subject label the adapter disabled.
    pub label: String,
    /// Exact disable record identity. The all-zero absent identity names no
    /// record, so the disable is recorded as unobserved.
    pub disable_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact adapter identity. An empty identity names no adapter, so the
    /// disable is recorded as unobserved.
    pub adapter_identity: String,
    /// Whether the adapter observed the subject stopped.
    pub is_disabled: bool,
    /// Observed in-flight request count, never a planned count.
    pub in_flight: u32,
}

/// Exact request for one enumerated location operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeletionRequest {
    /// Artifact whose payload is affected.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Payload content identity selected for the operation.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Concrete location identity.
    pub location_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Location class.
    pub location_class: neural_stream_memory_ir_core::retention::LocationClass,
    /// Planned operation for this location.
    pub action: neural_stream_memory_ir_core::retention::LocationAction,
    /// Authority decision covering a destructive operation, when required.
    pub authority_decision: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Observed outcome of one location operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeletionOutcome {
    /// The adapter observed the payload become unavailable at this location.
    Succeeded,
    /// The adapter observed a failure. The payload may remain.
    Failed,
    /// The adapter could not determine the outcome. The payload may remain.
    Uncertain,
    /// No adapter was bound to this location.
    Unavailable,
}

/// Observed result of one location operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemovalObservation {
    /// Location the adapter acted on.
    pub location_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact adapter identity. An empty identity names no adapter, so the
    /// outcome is recorded as unobserved, whatever it reports.
    pub adapter_identity: String,
    /// Observed outcome for this location.
    pub outcome: DeletionOutcome,
    /// Observed per-location record identity, when one was produced.
    pub record_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Source-bound request for an authorized, atomic eligibility transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalRequest {
    /// Exact source artifact, not a dependent or candidate.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Immutable source content identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current publication status that the adapter must compare atomically.
    pub previous_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Publication status required before a withdrawal can be claimed.
    pub next_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Reviewed retention policy bound to the source.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority that the adapter must recheck at the effect boundary.
    pub authority: neural_stream_memory_ir_core::retention::AuthorityFacts,
    /// Supplied decision time for the authorization window.
    pub current_time: i64,
}

/// Independently observed source status after the outbound transition attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawalObservation {
    /// Exact source artifact observed by the adapter.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact source content identity observed by the adapter.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Status before the adapter's compare-and-transition operation.
    pub previous_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Actual source status read after the attempted effect.
    pub current_status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Policy identity checked against the source.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority decision identity checked at the effect boundary.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of the adapter reporting the observation.
    pub adapter_identity: String,
    /// Durable transition record, if one was observed.
    pub record_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Whether the adapter confirmed an authorized source transition.
    pub is_observed: bool,
}

/// Recheck source eligibility and authority before withdrawing active use.
pub trait WithdrawalPort {
    /// Atomically compare the source and authority, transition its active
    /// status, and independently read back the resulting publication state.
    /// Failure or uncertainty never constitutes an observed withdrawal.
    fn withdraw_eligibility(
        &mut self,
        request: &WithdrawalRequest,
    ) -> Result<WithdrawalObservation, crate::materialization::PortFailure>;
}

/// Durably fence new routes for one dependent or derivative.
pub trait RouteFencePort {
    /// Recheck authority atomically and preserve the fence through later
    /// failures. The complete subject is the durable idempotency key.
    fn fence_routes(
        &mut self,
        subject: &Subject,
    ) -> Result<FenceObservation, crate::materialization::PortFailure>;
}

/// Disable one subject after its routing fence was observed.
pub trait DisablePort {
    /// Report the observed in-flight count, never a planned count.
    fn disable_subject(
        &mut self,
        subject: &Subject,
    ) -> Result<DisableObservation, crate::materialization::PortFailure>;
}

/// Remove or purge one enumerated location through an observed adapter.
pub trait RemovalPort {
    /// Return only observed facts. A failure is never a successful deletion.
    fn remove_location(
        &mut self,
        request: &DeletionRequest,
    ) -> Result<RemovalObservation, crate::materialization::PortFailure>;
}

/// Read prior receipts and persist one new receipt.
pub trait ReceiptPort {
    /// Return the exact prior receipt for this retry identity, when one exists.
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<super::evidence::Receipt>, crate::materialization::PortFailure>;

    /// Persist exactly one retention receipt.
    fn record_receipt(
        &mut self,
        receipt: &super::evidence::Receipt,
    ) -> Result<(), crate::materialization::PortFailure>;
}
