macro_rules! identity_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        pub struct $name(neural_stream_memory_ir_contracts_core::ContentIdentity);

        impl $name {
            /// Wrap a caller-verified content identity.
            #[must_use]
            pub const fn from_content(
                identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
            ) -> Self {
                Self(identity)
            }

            /// Return the caller-verified content identity.
            #[must_use]
            pub const fn content_identity(
                self,
            ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
                self.0
            }
        }
    };
}

identity_type!(ProposalIdentity, "Exact identity of one candidate patch.");
identity_type!(
    ModelIdentity,
    "Exact identity of one proposer model or rule."
);
identity_type!(CompilerIdentity, "Exact identity of one compiler contract.");
identity_type!(CorpusIdentity, "Exact identity of one frozen corpus.");
identity_type!(FamilyIdentity, "Exact identity of one incident family.");
identity_type!(
    SnapshotIdentity,
    "Exact identity of one immutable snapshot."
);
identity_type!(RollbackIdentity, "Exact identity of one rollback plan.");
identity_type!(ReviewIdentity, "Exact identity of one external review.");

/// Deterministic learned-memory patch policy failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatchError {
    /// A bounded collection was empty or exceeded policy.
    InvalidCount {
        /// Invalid bounded collection.
        field: &'static str,
    },
    /// An identity was absent or duplicated.
    InvalidIdentity {
        /// Invalid identity field.
        field: &'static str,
    },
    /// The proposal parent does not match the current repository epoch.
    ParentEpochMismatch,
    /// Consolidation was requested before its epoch boundary closed.
    EpochBoundaryOpen,
    /// A note was not part of the frozen consolidation input.
    NoteBindingMismatch,
    /// An operation used an absent or unbounded target.
    TargetNotExact,
    /// A new target already exists.
    NewTargetExists,
    /// An existing target is absent, inactive, or has another family.
    ExistingTargetMismatch,
    /// An operation selected a family that its kind cannot produce.
    OperationFamilyMismatch,
    /// A no-op or abstention carried a target or a dependency, a no-op carried
    /// abstention detail, or an abstention lacked it.
    TerminalOperationMismatch,
    /// Abstention detail was attached to an operation other than an abstention.
    AbstentionMismatch,
    /// Supporting evidence was absent, retracted, expired, or not admitted.
    EvidenceNotAdmitted,
    /// A model note was presented as source evidence.
    ModelNoteIsNotEvidence,
    /// Evidence identities were duplicated across one semantic binding.
    DuplicateEvidence,
    /// Conflicting evidence was collapsed instead of preserved.
    ConflictMustBePreserved,
    /// Uncertainty was outside the fixed-point range.
    InvalidUncertainty,
    /// A dependency was absent or unbounded.
    DependencyMismatch,
    /// Current proposal authority was absent, expired, or mismatched.
    ProposalAuthorityDenied,
    /// A model request exceeded its input or output budget.
    ModelBudgetExceeded,
    /// Corpus data was incomplete or duplicated.
    CorpusInvalid,
    /// One incident family crossed a forbidden split boundary.
    FamilyLeakage,
    /// Final-family data was requested before final evaluation.
    FinalDataUnavailable,
    /// Evaluation omitted or duplicated a required baseline.
    BaselineSetMismatch,
    /// Evaluation arms did not use exactly equal budgets.
    BudgetMismatch,
    /// An evaluation metric was outside its declared range.
    MetricOutOfRange,
    /// Proposer, reviewer, verifier, judge, or promoter overlapped.
    RoleSeparationFailed,
    /// External review or verifier evidence did not pass.
    ReviewFailed,
    /// The judge vetoed promotion.
    JudgeVetoed,
    /// Promotion authority was absent, expired, or mismatched.
    PromotionAuthorityDenied,
    /// The selected evaluation verdict does not support this promotion.
    CandidateNotSelected,
    /// Parent snapshot or rollback identity was invalid.
    RecoveryBindingMissing,
}
