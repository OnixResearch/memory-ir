//! Deterministic parametric-memory materialization campaign.
//!
//! Fixture adapters here are used only by this campaign. They exercise the
//! injected dataset, tensor-store, evaluator, rebuild, and quiescence ports
//! without authenticating execution, promoting a candidate, or contacting a
//! production service.

mod effects;
/// Bounded fixture inputs: pilot parsing and row-admission rejection checks.
pub mod inputs;
/// Injected dataset, store, evaluator, and rebuild port adapters.
pub mod ports;
/// Matched-arm measurement and routing admission observations.
pub mod report;
mod run;
/// Static fixture inputs: manifest, routing scope, and quiescence request.
pub mod study;

pub use super::observation::{
    ArmRow, BaseRow, BenefitRow, Campaign, Control, CostRow, DatasetRow, FallbackRow,
    InterferenceRow, PrivacyRow, ProductRow, ReplayRow, TrainingRow,
};
pub use ports::{Artifacts, PilotHost};
pub use run::evaluate;

/// Rows scored in one admitted partition.
pub const PARTITION_ROWS: u32 = 16;
/// Admitted partitions in the frozen protocol.
pub const PARTITION_COUNT: u32 = 3;
/// Separate reported dimensions, in frozen order.
pub const DIMENSIONS: [&str; 9] = [
    "benefit",
    "worst-family-quality",
    "interference",
    "privacy",
    "calibration",
    "base-regression",
    "cost",
    "replay",
    "corruption",
];

/// Bounded shell fixture failure. No variant reports an observed success.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The bounded pilot or product input could not be read or decoded, or
    /// the pilot or output path is empty.
    Input,
    /// The injected dataset or held-out cohort failed frozen admission.
    Dataset,
    /// An observed product failed bounded numerical admission.
    Product,
    /// A manifest, scope, or quiescence binding was rejected.
    Binding,
    /// A frozen control did not hold.
    Control,
}

impl core::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "materialization fixture failure: {self:?}")
    }
}

impl std::error::Error for Failure {}

/// Content identity of the unbound all-zero digest.
const UNBOUND_DIGEST: neural_stream_memory_ir_contracts_core::ContentIdentity =
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);

/// Fixed deterministic identity for fixture bindings.
#[must_use]
pub const fn identity(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

/// Whether one content identity still carries the unbound zero digest.
#[must_use]
fn is_unbound_digest(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.eq(&UNBOUND_DIGEST)
}

/// Build one named control.
pub const fn control(name: &'static str, is_passed: bool) -> Control {
    Control { name, is_passed }
}
