//! Repository application shell, ports, authority adapter, and one-file publication.
//!
//! The core decides transitions and recovery actions. This shell sequences only
//! admitted plans, rechecks current authority after durable commit, and builds
//! receipts from adapter observations. A plan is never reported as execution.

mod evidence;
mod flow;
mod issue;
mod pointer;
mod ports;
mod seal;
mod simulation;

pub use evidence::{ExecutionStatus, ReceiptInput, RepositoryReceipt, build_receipt};
pub use flow::{ExecutionOutcome, execute_transaction};
pub use issue::ExecutionFailure;
pub use pointer::{ADAPTER_ID, DurableFileAdapter, publish_with};
pub use ports::{
    ActivePointerPort, AtomicCommitPort, AtomicObservation, AuthorityObservation, AuthorityPort,
    CanonicalWrite, PointerObservation, ReceiptPort, StatePort,
};
pub use seal::{
    AuthorityBindingRequest, OperationIdentities, bind_animus_authority, operation_identities,
};
pub use simulation::{CampaignOutput, RecoveryRow, ScenarioRow, evaluate_campaign};
