//! Pinned Choregraph projection and Animus authority adapters.
//!
//! Choregraph owns global role admission and endpoint projection. The Neural
//! Stream core owns session, authority, delivery, effect-plan, and recovery
//! policy. This shell performs only exact translation and orchestration.

/// Deterministic four-protocol conformance and recovery campaign.
pub mod campaign;
mod chaos;
mod compiler;
mod endpoint;
mod execution;

pub use chaos::{CHAOSCONTROL_REVISION, RecoveryCampaign, run_recovery_campaign};
pub use compiler::{
    CHOREGRAPH_REVISION, CompiledProtocol, OWNER_GRANT, ProjectionObservation, TRELLIS_REVISION,
    compile_protocol,
};
pub use endpoint::{LocalDirection, TypedLocalQuotation, TypedMessageStep, map_local_protocol};
pub use execution::{
    AuthorityBindingRequest, RuntimeCapabilityRequest, RuntimeOutcome, RuntimePorts,
    RuntimeReceipt, RuntimeRequest, UnrecordedReceipt, authority_adapter_identity,
    authority_binding_identity, authority_operation_identities, bind_animus_authority,
    execute_message, record_observed, runtime_services_identity,
};

/// Bounded failure from the Choregraph adapter or choreography shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChoreographyFailure {
    /// Choregraph rejected the global protocol or canonical artifact.
    ChoregraphProjection,
    /// The adapter could not encode its reviewed Choregraph input.
    ChoregraphEncoding,
    /// An exact external identity was malformed.
    Identity,
    /// The typed-skill core rejected a local quotation.
    TypedQuotation,
    /// The Neural Stream protocol core rejected the supplied facts.
    Protocol(neural_stream_memory_ir_core::choreography::ProtocolError),
    /// The pinned source or semantic identity differs from the admitted cohort.
    SourceCohortMismatch,
    /// A projection omitted, duplicated, or changed one participant.
    ProjectionMismatch,
    /// The Animus authority seal is absent or has a different exact scope.
    AuthoritySealMismatch,
    /// A runtime message, effect, or receipt port failed.
    RuntimePort,
    /// The receipt port failed after delivery and any effect were observed.
    ///
    /// The effect happened: the payload's state records it and its receipt is
    /// complete. Pass the payload to [`record_observed`] to record the receipt
    /// without another delivery or effect. Retrying [`execute_message`] from
    /// the payload's state returns the prior acknowledgement and records
    /// nothing; a retry from an earlier state would run the effect again.
    /// `record_observed` returns the payload's state, the state right after
    /// the original message, so a caller that has since delivered from the
    /// payload's state keeps its later state and uses only the receipt.
    ReceiptUnrecorded(Box<UnrecordedReceipt>),
    /// ChaosControl rejected the bounded simulation or receipt.
    ChaosControl,
    /// A deterministic fixture invariant failed.
    FixtureInvariant,
}

impl core::fmt::Display for ChoreographyFailure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "critical-memory choreography failure: {self:?}")
    }
}

impl std::error::Error for ChoreographyFailure {}

impl From<neural_stream_memory_ir_core::choreography::ProtocolError> for ChoreographyFailure {
    fn from(error: neural_stream_memory_ir_core::choreography::ProtocolError) -> Self {
        Self::Protocol(error)
    }
}

impl From<neural_stream_concatenative_skill_core::SkillError> for ChoreographyFailure {
    fn from(_error: neural_stream_concatenative_skill_core::SkillError) -> Self {
        Self::TypedQuotation
    }
}
