/// Returned opaque bytes, not an interpreted tensor or verified claim.
#[derive(Debug, Eq, PartialEq)]
pub struct ProductBytes {
    /// Role actually read by the adapter.
    pub role: neural_stream_memory_ir_core::materialization::build::Role,
    /// Store actually read by the adapter.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// True only after complete immutable-product acquisition, never truncation.
    pub complete: bool,
    /// Actual returned bytes. The port must bound allocation before reading.
    pub bytes: Vec<u8>,
}

/// An observed batch, including incomplete acquisition. Not acceptance evidence.
#[derive(Debug, Eq, PartialEq)]
pub struct Returned {
    /// Scope consumed at the effect boundary.
    pub scope: neural_stream_memory_ir_core::materialization::build::Scope,
    /// Authority decision consumed by the host.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Actual read admission time, after the current authority check.
    pub admitted_at: i64,
    /// Tensor and transcript observations. Incomplete reads must remain marked.
    pub products: [ProductBytes; 2],
}

/// Trusted bounded content acquisition, independent of execution authentication.
///
/// The adapter must enforce current authority atomically at each protected read,
/// reject stale/revoked permissions, preserve actual scope/store/time, and bound
/// allocation and I/O. Complete means the entire immutable object, not a prefix.
/// A timeout or cancellation must stop work and never retry automatically.
/// Implementations that return an error cannot imply no partial read occurred.
pub trait ProductReadPort {
    /// Perform at most one batch under this fresh permission.
    fn read(
        &mut self,
        permit: &neural_stream_memory_ir_core::materialization::build::ReadPermit,
    ) -> Result<Returned, crate::materialization::PortFailure>;
}

/// Bounded metadata retained even when returned bytes fail admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Transfer {
    /// Actual scope returned by the port.
    pub scope: neural_stream_memory_ir_core::materialization::build::Scope,
    /// Actual permission reported by the port.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Actual admission time reported by the port.
    pub admitted_at: i64,
    /// Returned lengths, not producer-advertised lengths.
    pub byte_counts: [u64; 2],
    /// Whole-product completion flags.
    pub complete: [bool; 2],
    /// Measured hashes, only after both size bounds pass.
    pub measured:
        Option<[neural_stream_memory_ir_core::materialization::build::MeasuredProduct; 2]>,
}

/// Fully hashed and currently authorized opaque contents. No tensor semantics.
#[derive(Debug, Eq, PartialEq)]
pub struct Loaded {
    pub(super) evidence: neural_stream_memory_ir_core::materialization::build::Evidence,
    pub(super) products: [Vec<u8>; 2],
}

impl Loaded {
    /// Accepted byte/store/role evidence, not trained status or promotion.
    #[must_use]
    pub const fn evidence(
        &self,
    ) -> &neural_stream_memory_ir_core::materialization::build::Evidence {
        &self.evidence
    }
    /// Immutable complete tensor and transcript buffers, in role order.
    #[must_use]
    pub const fn products(&self) -> &[Vec<u8>; 2] {
        &self.products
    }
}

/// Admission and effect failures remain separate from returned observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadError {
    /// The complete training plan does not match its canonical identity.
    Binding,
    /// Execution evidence or fresh authority could not be obtained.
    Evidence(crate::materialization::PortFailure),
    /// Content I/O failed; partial effects are unknown and are not retried.
    Read(crate::materialization::PortFailure),
    /// A returned buffer is only a prefix of its advertised object.
    Incomplete,
    /// Pure scope, content, time, or resource admission rejected the observation.
    Domain(neural_stream_memory_ir_core::materialization::build::Error),
}

/// No accepted buffers are exposed on any failure, including post-read denial.
#[derive(Debug, Eq, PartialEq)]
pub struct LoadAttempt {
    /// Actual bounded return metadata, including rejected observations.
    pub returned: Option<Transfer>,
    /// Present only after both record refreshes and complete-byte admission.
    pub accepted: Option<Loaded>,
    /// Exact failure without retry or promotion.
    pub failure: Option<LoadError>,
}
