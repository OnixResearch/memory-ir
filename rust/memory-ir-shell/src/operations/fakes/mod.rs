//! Controlled fake adapters for every external operations owner.
//!
//! Fakes return deterministic domain facts only. No fake holds key material,
//! contacts a host, or reads a credential.

mod custodian;
mod restoring;
mod telemetry;
mod traffic;

pub use custodian::{Custody, Feed};
pub use restoring::{Fencer, Restorer, staged};
pub use telemetry::{Collector, Console, Ledger};
pub use traffic::{Switchboard, Writer};

/// Observed execution of one admitted operator plan, or the port failure.
type Executed = Result<
    Option<neural_stream_memory_ir_core::operations::Execution>,
    crate::materialization::PortFailure,
>;

/// Observed active release after one switch request, or the port failure.
type Switched = Result<
    Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    crate::materialization::PortFailure,
>;

/// Every previously admitted operator request, or the port failure.
type Admitted = Result<
    Vec<neural_stream_memory_ir_core::operations::ActionRequest>,
    crate::materialization::PortFailure,
>;
