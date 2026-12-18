/// Fail-closed looped-model source or accounting rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The configuration named a branch, tag, or other mutable reference, or the
    /// all-zero null commit, which names no commit.
    MutableRevision,
    /// The member, repository, or immutable revision is not registered by exactly
    /// one frozen row, or that row names the absent repository.
    UnregisteredSource,
    /// Observed configuration, weight, tokenizer, or template bytes changed, or the
    /// frozen row binds the absent file manifest.
    FilesChanged,
    /// License, notice, or intended-use warning evidence is absent or changed.
    NoticeMissing,
    /// The custom inference code has no completed review; a review of the absent
    /// identity reviewed nothing.
    CodeUnreviewed,
    /// Observed custom inference code differs from the reviewed bytes.
    CodeChanged,
    /// The runtime, dependency lock, backend, precision, or restore path is unpinned,
    /// or pinned to the absent identity.
    RuntimeUnpinned,
    /// The observed runtime differs from the pinned runtime.
    RuntimeDrift,
    /// Requested depth is zero or exceeds the trained depth, or the model has no
    /// decoder layers.
    DepthOutOfRange,
    /// Executed or selected steps are inconsistent with the request.
    StepCountInvalid,
    /// Per-step decode or gate observations do not match executed steps, a gate
    /// exceeds one million parts per million, or the learned exit threshold
    /// does, so that no gate could reach it.
    StepObservationMismatch,
    /// The exit evidence contradicts the executed-step trace.
    TraceInconsistent,
    /// Work arithmetic overflowed its bounded integer range.
    WorkOverflow,
}
