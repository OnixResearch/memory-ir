//! Bounded native record inspection through independently authenticated evidence.
//!
//! No live issuer, native executor, or promotion adapter is selected.
//! Complete product acquisition still needs independently authenticated facts.
//! A configured evidence adapter is a trust boundary, not an untrusted callback.

mod codec;
mod flow;
mod intake;
/// Bounded current-process kernel observations, not execution authority.
#[cfg(target_os = "linux")]
pub mod memory;
mod projection;

pub use flow::{Checked, inspect};
pub use intake::{
    ContentAccessPort, ContentLease, LoadAttempt, LoadError, Loaded, ProductBytes, ProductReadPort,
    Returned, Transfer, load,
};
#[cfg(unix)]
pub use intake::{FileFailure, LocalReader, ProductFile};

/// Maximum complete native request bytes, before parsing or evidence lookup.
pub const REQUEST_LIMIT_BYTES: usize = 1 << 16;
/// Maximum complete native observation bytes, before parsing or evidence lookup.
pub const OBSERVATION_LIMIT_BYTES: usize = 1 << 17;

/// Native interoperability records, not credentials or an execution witness.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    /// Complete Mantle request JSON. The input is not a generic CLI report.
    pub request: &'a [u8],
    /// Complete Mantle observation JSON. Nothing after this document is ignored.
    pub observation: &'a [u8],
}

/// Native adapter, evidence-service, or deterministic admission failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// An input record is empty or exceeds the transport bound.
    RecordLimit,
    /// Closed native decoding failed, including trailing or duplicate fields
    /// and a native request, log, or observation identity that names the
    /// all-zero absent digest, whether or not the scope projects it.
    Wire,
    /// The pinned owner rejected the native request or observation.
    Owner(mantle_build_contract::ContractError),
    /// This decoder cannot translate an advertised product label.
    ProductLabel,
    /// The plan does not match its recomputed canonical training bytes.
    TrainingBinding,
    /// Authentication or current evidence acquisition failed. No retry occurs.
    Evidence(super::PortFailure),
    /// The domain rejected the authenticated facts or projected observation.
    Domain(neural_stream_memory_ir_core::materialization::build::Error),
}

/// Independent authentication of retained execution facts and current authority.
///
/// Implementations MUST verify issuer identity, issuer authority, revocation,
/// complete native request lowering, actual input admission, and exact execution
/// scope. They MUST bind both complete record digests and native identities to
/// the canonical training binding. Product identity meaning must come from that
/// evidence, not from the digest's syntax. Missing evidence fails closed.
///
/// Returned facts MUST come from authenticated retained execution evidence and
/// current authority, never by echoing this query. The query is not a witness.
/// Neither a valid Mantle identity nor an Animus planning seal proves execution.
/// There is no production implementation or credential discovery in this module.
pub trait ExecutionEvidencePort {
    /// Authenticate one exact record pair. The adapter owns timeouts/cancellation.
    fn authenticate(
        &mut self,
        presented: neural_stream_memory_ir_core::materialization::build::RecordBinding,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::build::RecordEvidence,
        super::PortFailure,
    >;
}
