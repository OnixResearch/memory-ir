/// Shell or adapter failure kept separate from domain rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExecutionFailure {
    /// A deterministic evidence fixture contains invalid static input.
    FixtureInput,
    /// Repository state could not be loaded.
    LoadState,
    /// The functional core rejected the request.
    Domain(neural_stream_memory_ir_store_core::store::TransitionError),
    /// Atomic transaction adapter failed without a usable observation.
    AtomicAdapter,
    /// Atomic observation did not bind the admitted plan, or reported no
    /// phase, a phase other than `Prepared`, `Committed` and
    /// `FailedBeforeCommit`, a repeated or out-of-order phase, or both
    /// outcomes.
    AtomicObservationMismatch,
    /// Canonical bytes or atomic stored-content observation disagrees.
    CanonicalMismatch,
    /// Current authority could not be obtained or validated.
    AuthorityAdapter,
    /// Animus authority seal was not sealed or lacked an exact scope.
    AuthoritySealMismatch,
    /// Kamacite rejected an exact semantic-operation descriptor.
    KamaciteSemanticOperation,
    /// Active-pointer publication adapter failed without a usable observation.
    /// After a durable commit, [`super::execute_transaction`] records the
    /// publication as uncertain instead of returning this.
    PublicationAdapter,
    /// Publication observation did not bind the requested epoch or named a
    /// non-terminal phase. After a durable commit,
    /// [`super::execute_transaction`] records the publication as uncertain
    /// instead of returning this.
    PublicationObservationMismatch,
    /// The one-file adapter refused a request naming the absent epoch or
    /// authority decision, or Durable File Publication rejected the bounded
    /// request or observations.
    DurablePublication,
    /// Receipt projection failed.
    ReceiptProjection,
    /// Receipt recording failed after the represented observations. A
    /// [`super::ReceiptPort`] returns this; [`super::execute_transaction`]
    /// reports it to its caller as [`Self::ReceiptUnrecorded`].
    ReceiptAdapter,
    /// The receipt port failed after the observations this receipt represents,
    /// so it is their only record: its status says whether a durable commit
    /// or a publication happened. Do not execute the request again; record
    /// this exact receipt through the same [`super::ReceiptPort`].
    ReceiptUnrecorded(Box<super::evidence::RepositoryReceipt>),
}

impl core::fmt::Display for ExecutionFailure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "repository shell failure: {self:?}")
    }
}

impl std::error::Error for ExecutionFailure {}

impl From<neural_stream_memory_ir_store_core::store::TransitionError> for ExecutionFailure {
    fn from(value: neural_stream_memory_ir_store_core::store::TransitionError) -> Self {
        Self::Domain(value)
    }
}
