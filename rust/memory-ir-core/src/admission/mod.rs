//! Deterministic admission policy for external memory evidence inputs.
//!
//! The module consumes typed payloads plus explicit source, authority, time,
//! identity, sensitivity, replay, policy, and repository-parent facts. It emits
//! decisions and effect plans only. Decoding, authentication, hashing,
//! redaction, quarantine, persistence, clocks, and receipts remain in shells.

mod checks;
mod evaluate;
mod model;
mod outcome;
mod replay;

pub use evaluate::decide;
pub use model::{
    AdmitEvidenceCommand, AuthorityFacts, EvidenceInputRole, Policy, PriorFacts, PriorOutcome,
    SensitivityFacts, SourceFacts, SourceRole, TimeFacts,
};
pub use outcome::{
    AcceptedSensitivity, Decision, Event, EvidencePersistencePlan, QuarantineAction,
    QuarantinePlan, RejectedEvidence, Rejection, Replayed,
};
