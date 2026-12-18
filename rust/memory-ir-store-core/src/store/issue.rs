/// Deterministic repository-policy rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransitionError {
    /// Current time was not supplied explicitly.
    MissingCurrentTime,
    /// Authority was absent, expired, or lacked the requested action.
    AuthorityRejected,
    /// Repository policy contains a zero or unusable bound.
    InvalidRepositoryPolicy,
    /// Supplied current repository facts violate uniqueness or policy bounds.
    InvalidRepositoryState,
    /// An identity the produced plan records or binds, or one that a supplied
    /// epoch, prior outcome, or artifact record names, was the all-zero sentinel.
    MissingIdentity,
    /// The expected parent is no longer active.
    StaleParent,
    /// A transaction identity was reused for different request content.
    TransactionReplayConflict,
    /// An idempotency identity was reused by another transaction.
    IdempotencyConflict,
    /// The new transition epoch collides with a retained epoch.
    EpochIdentityConflict,
    /// A logical artifact identity was bound to different canonical bytes.
    ImmutableArtifactConflict,
    /// A transaction repeats an artifact identity.
    DuplicateArtifact,
    /// A transaction changes one graph edge source, target, and relation, one
    /// status target, or one event identity more than once.
    DuplicateChange,
    /// Event categories do not match the requested commit or rollback mode.
    EventModeMismatch,
    /// A graph or status change references no current or staged artifact.
    UnknownArtifact,
    /// A graph edge change names one artifact as both its source and its
    /// target.
    SelfEdge,
    /// The transaction has no declared state change.
    EmptyTransaction,
    /// One declared collection exceeds policy bounds.
    TransactionLimitExceeded,
    /// Rollback authority is absent.
    RollbackAuthorityRejected,
    /// The selected rollback target is not retained.
    RollbackTargetMissing,
    /// The selected rollback target is already active and is not a prior epoch.
    RollbackTargetNotPrior,
    /// Recovery facts do not match the plan.
    RecoveryIdentityMismatch,
}
