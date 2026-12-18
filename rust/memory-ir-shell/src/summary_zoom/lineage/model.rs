//! Application-owned source and canonical-content observation ports.

/// Immutable source bytes observed at the requested authorized epoch.
pub struct SourceObservation<'a> {
    /// Epoch actually read.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact full-source identity observed by the adapter.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete available immutable source bytes.
    pub bytes: &'a [u8],
}

/// Read exact source content after an authoritative authorized query.
pub trait SourcePort: super::super::invalidation::GraphPort {
    /// Return available bytes for this exact queried source, not another epoch.
    fn read_source<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
        max_bytes: u32,
    ) -> Result<SourceObservation<'a>, Error>;
}

/// Observed canonical candidate and manifest returned under fresh authority.
pub struct ContentObservation<'a> {
    /// Original epoch containing the atomically committed content, which may
    /// precede the authorized read epoch of the query record.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Artifact bound by the atomic write.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact canonical candidate digest.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical candidate bytes.
    pub content: &'a [u8],
    /// Exact ordered manifest digest.
    pub manifest_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical ordered manifest bytes.
    pub manifest: &'a [u8],
    /// Evidence-input role retained by the canonical byte store.
    pub role: neural_stream_memory_ir_core::admission::EvidenceInputRole,
    /// Source role retained by the canonical byte store.
    pub source_role: neural_stream_memory_ir_core::admission::SourceRole,
    /// Accepted command identity retained by the canonical byte store.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Accepted evidence-input receipt observed after repository publication.
    pub admission: &'a crate::ingestion::AdmissionReceipt,
    /// Exact repository receipt linked by that admission receipt.
    pub repository: &'a crate::commit::RepositoryReceipt,
}

/// Application-owned authoritative byte read; a metadata scan is not readback.
/// Implementations MUST return the original commit epoch and actually recorded
/// admission and repository receipts associated with these bytes, not a newer
/// read epoch or caller-supplied metadata.
pub trait ContentPort {
    /// Read both canonical byte streams under this principal's query authority.
    fn read_content<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<ContentObservation<'a>, Error>;
}

/// Closed failure; no candidate is asserted as verified truth.
#[derive(Debug)]
pub enum Error {
    /// Coarse principal-facing unavailability: no exact identity, count or reason.
    Unavailable,

    /// Pure lineage and role rejection.
    Lineage(neural_stream_memory_ir_core::summary_zoom::Failure),
    /// Candidate role, hashes, admitted input, or canonical format mismatched.
    Binding,
    /// Source read or content read failed to match authoritative observations.
    Content,
    /// Authoritative query did not admit exact content/provenance access.
    Query(crate::query::OperationFailure),
    /// Evidence input or repository admission failed.
    Admission(crate::ingestion::OperationFailure),
    /// Packed Preserves codec refused supplied bytes.
    Canonical(kamacite_core::PreservesCodecError),
    /// Candidate payload projection failed.
    Payload(crate::kamacite::error::Failure),
}

impl From<kamacite_core::PreservesCodecError> for Error {
    fn from(value: kamacite_core::PreservesCodecError) -> Self {
        Self::Canonical(value)
    }
}
