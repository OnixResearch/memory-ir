/// Bounded shell failure during evidence-input admission.
#[derive(Debug)]
pub enum OperationFailure {
    /// Inbound transport mapping failed.
    Inbound(super::adapter::InboundError),
    /// A quarantine adapter failed.
    QuarantineAdapter,
    /// A redaction adapter failed.
    RedactionAdapter,
    /// An adapter observation did not bind the requested input, named the
    /// absent identity or no adapter, or reported an unsafe result.
    ObservationMismatch,
    /// A model-derived summary lacks a validated canonical lineage batch.
    DerivedSummaryMissingLineage,
    /// Redacted replacement failed deterministic re-admission.
    RedactionReadmission,
    /// Versioned repository execution failed.
    Repository(crate::commit::ExecutionFailure),
    /// Admission receipt persistence failed. An
    /// [`super::AdmissionReceiptPort`] returns this; [`super::execute`]
    /// reports it to its caller as [`Self::ReceiptUnrecorded`].
    ReceiptAdapter,
    /// The effects `admission` records happened (quarantine, redaction, and
    /// the repository commit and publication, as its fields say), but it is
    /// not recorded, and it is the only record by which a retry of the
    /// request is recognised. Do not execute the request again: record
    /// `repository` first when it is set, then `admission`.
    ReceiptUnrecorded {
        /// Receipt to record through [`super::AdmissionReceiptPort`].
        admission: Box<super::evidence::AdmissionReceipt>,
        /// Repository receipt that its own port also failed to record, which
        /// `admission` links; record it through [`crate::commit::ReceiptPort`].
        repository: Option<Box<crate::commit::RepositoryReceipt>>,
    },
    /// The flow failed with `failure` after the quarantine port ran, and the
    /// admission receipt recording what was observed before that failure
    /// could not be recorded either. The failure is the repository step's,
    /// or, before it, a refused quarantine or redaction observation, a
    /// failed redaction adapter or a refused re-admission. Do not execute
    /// the request again: record `admission`; `failure` says why the input
    /// was not published.
    RepositoryFailureUnrecorded {
        /// Receipt to record through [`super::AdmissionReceiptPort`].
        admission: Box<super::evidence::AdmissionReceipt>,
        /// Failure that followed the quarantine port.
        failure: Box<OperationFailure>,
    },
    /// Fixture construction or serialization failed.
    Fixture,
}

impl core::fmt::Display for OperationFailure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "evidence ingestion failure: {self:?}")
    }
}

impl std::error::Error for OperationFailure {}

impl From<super::adapter::InboundError> for OperationFailure {
    fn from(value: super::adapter::InboundError) -> Self {
        Self::Inbound(value)
    }
}

impl From<crate::commit::ExecutionFailure> for OperationFailure {
    fn from(value: crate::commit::ExecutionFailure) -> Self {
        Self::Repository(value)
    }
}
