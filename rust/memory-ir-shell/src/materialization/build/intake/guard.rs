/// A host-owned lease for the exact record, product, and authority scope.
///
/// Implementations must keep authorization and store immutability valid while
/// the lease lives. Revocation must serialize with protected operations. This
/// contract does not authenticate an arbitrary caller-supplied implementation.
pub trait ContentLease {
    /// Obtain current time and fail on revocation/cancellation before an I/O step.
    fn checkpoint(&mut self) -> Result<i64, crate::materialization::PortFailure>;
}

/// External authority and immutable-store coordination at the read boundary.
/// The lease must authenticate the exact permit, not merely accept its fields.
pub trait ContentAccessPort {
    /// Host guard holding the required authorization and immutable-store lease.
    type Lease<'a>: ContentLease
    where
        Self: 'a;

    /// Acquire the exact authority/store lease before opening product files.
    fn enter(
        &mut self,
        permit: &neural_stream_memory_ir_core::materialization::build::ReadPermit,
    ) -> Result<Self::Lease<'_>, crate::materialization::PortFailure>;
}
