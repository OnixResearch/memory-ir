//! Repository query application operation, ports, conformance, and receipts.
//!
//! The shell obtains authoritative and optional index or cache records. The
//! functional core applies all filtering, authority, ordering, paging, recall,
//! and conformance policy.

mod evidence;
/// Bounded query, accelerator, snapshot, and recall campaign.
pub mod fixture;
pub(crate) mod flow;
mod issue;
mod ports;

pub use evidence::{Receipt, SelectedSource};
pub use flow::{Response, Source, execute, recall};
pub use issue::OperationFailure;
pub use ports::{ReceiptPort, RepositoryPort, ScanObservation};
