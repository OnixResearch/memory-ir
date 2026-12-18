//! Evidence-input application operation and shell-owned ports.
//!
//! Inbound adapters preserve transport observations. The deterministic core
//! decides admission. This shell executes only returned redaction, quarantine,
//! and repository plans, then records bounded observed receipts.

mod adapter;
mod evidence;
/// Bounded deterministic evidence-input campaign.
pub mod fixture;
mod flow;
mod issue;
mod ports;
mod repository;

pub use adapter::{
    AdmissionContext, DecodedInboundEnvelope, DecodedSensitivity, InboundError,
    KAMACITE_SOURCE_ADAPTER, map_inbound,
};
pub use evidence::{AdmissionReceipt, AdmissionStatus};
pub use flow::{AdmissionOutcome, AdmissionRequest, execute};
pub use issue::OperationFailure;
pub use ports::{
    AdmissionReceiptPort, QuarantineObservation, QuarantinePort, RedactionObservation,
    RedactionPort, VALENCE_REDACTION_ADAPTER, VALENCE_REVISION,
};
pub use repository::VersionedWriteContext;
