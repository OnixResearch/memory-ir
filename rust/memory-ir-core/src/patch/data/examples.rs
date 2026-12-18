/// Frozen corpus split.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DatasetSplit {
    /// Development-only examples.
    Development,
    /// Selection-only examples.
    Selection,
    /// Held-out final examples.
    Final,
}

/// Trust label for one corrected training example.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TrustLabel {
    /// Human-reviewed correction.
    Reviewed,
    /// Deterministically replayed correction.
    Replayed,
    /// Adversarial or poisoning control.
    Adversarial,
}

/// One successful or failed incident trajectory.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct IncidentTrajectory {
    /// Exact trajectory identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the trajectory reached its intended result.
    pub succeeded: bool,
}

/// One complete frozen memory-diff example.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusExample {
    /// Exact example identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Incident family used for split leakage control.
    pub family: crate::patch::FamilyIdentity,
    /// Frozen split.
    pub split: DatasetSplit,
    /// Memory snapshot before admitted events.
    pub memory_before: crate::patch::SnapshotIdentity,
    /// Exact admitted event identities.
    pub events: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Successful and failed trajectories.
    pub trajectories: alloc::vec::Vec<IncidentTrajectory>,
    /// Corrected memory snapshot.
    pub memory_after: crate::patch::SnapshotIdentity,
    /// Exact patch oracle identity.
    pub patch_oracle: crate::patch::ProposalIdentity,
    /// Explicit trust label.
    pub trust: TrustLabel,
    /// Compiler that defines the example contract.
    pub compiler: crate::patch::CompilerIdentity,
    /// Policy that admitted the correction.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether this is a counterexample control.
    pub is_counterexample: bool,
}

/// Untrusted corpus before split and completeness admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusDraft {
    /// Exact corpus identity.
    pub identity: crate::patch::CorpusIdentity,
    /// Bounded examples.
    pub examples: alloc::vec::Vec<CorpusExample>,
}

/// Admitted immutable training corpus.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Corpus {
    identity: crate::patch::CorpusIdentity,
    examples: alloc::vec::Vec<CorpusExample>,
}

impl Corpus {
    /// Return the immutable corpus identity.
    #[must_use]
    pub const fn identity(&self) -> crate::patch::CorpusIdentity {
        self.identity
    }

    /// Return all admitted examples.
    #[must_use]
    pub fn examples(&self) -> &[CorpusExample] {
        self.examples.as_slice()
    }

    pub(in crate::patch) const fn admitted(
        identity: crate::patch::CorpusIdentity,
        examples: alloc::vec::Vec<CorpusExample>,
    ) -> Self {
        Self { identity, examples }
    }
}
