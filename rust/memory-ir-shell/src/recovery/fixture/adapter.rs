//! Deterministic recovery adapter harness for the bounded campaign.
//!
//! The harness is a simulation. It holds no authority, observes no durable
//! copy, and reports only configured observations, so no row proves a real
//! backup, fence, or failover.

pub(super) mod ports;

pub(super) struct Config {
    pub backup: super::sample::Backup,
    pub replica: super::sample::Replica,
    pub fencing: super::sample::Fencing,
    pub transition: super::sample::Transition,
    pub staging: super::sample::Staging,
    pub publication: super::sample::Publication,
    pub staged: Option<neural_stream_memory_ir_core::recovery::StagedRestore>,
    pub copies: Vec<(
        neural_stream_memory_ir_core::recovery::CopyFacts,
        super::sample::CopyBehaviour,
    )>,
    /// Whether the simulated copy adapter observes its enumeration complete.
    pub is_enumeration_complete: bool,
}

impl Config {
    /// Return the configured happy path for one drill.
    pub(super) fn passed() -> Self {
        Self {
            backup: super::sample::Backup::Complete,
            replica: super::sample::Replica::Fresh,
            fencing: super::sample::Fencing::Fenced,
            transition: super::sample::Transition::Confirmed,
            staging: super::sample::Staging::Complete,
            publication: super::sample::Publication::Published,
            staged: None,
            copies: Vec::new(),
            is_enumeration_complete: true,
        }
    }

    /// Return one enumerated copy pair list for a single-copy scope.
    pub(super) fn with_copy(
        mut self,
        copy: neural_stream_memory_ir_core::recovery::CopyFacts,
        behaviour: super::sample::CopyBehaviour,
    ) -> Self {
        self.copies.push((copy, behaviour));
        self
    }
}

/// One configured adapter observation of a staged restore.
pub(super) fn staged_facts() -> neural_stream_memory_ir_core::recovery::StagedRestore {
    neural_stream_memory_ir_core::recovery::StagedRestore {
        content_identity: super::sample::identity(0x11),
        graph_identity: super::sample::identity(0x12),
        history_identity: super::sample::identity(0x13),
        policy_identity: super::sample::identity(0x41),
        is_isolated: true,
        targets_active_repository: false,
        retention: super::sample::schedule(),
        corruption: neural_stream_memory_ir_core::recovery::CorruptionControl {
            injected: 2,
            detected: 2,
            missing_edges: 0,
        },
    }
}

/// Deterministic simulated recovery adapters.
pub(super) struct Harness {
    config: Config,
    receipts: Vec<crate::recovery::evidence::Receipt>,
    calls: u32,
    publication_calls: u32,
    transition_calls: u32,
}

impl Harness {
    /// Build one harness from a configuration.
    pub(super) fn new(config: Config) -> Self {
        Self {
            config,
            receipts: Vec::new(),
            calls: 0,
            publication_calls: 0,
            transition_calls: 0,
        }
    }

    /// Number of adapter calls observed so far.
    pub(super) fn calls(&self) -> u32 {
        self.calls
    }

    /// Number of active-pointer publication calls observed so far.
    pub(super) fn publication_calls(&self) -> u32 {
        self.publication_calls
    }

    /// Number of role-transition calls observed so far.
    pub(super) fn transition_calls(&self) -> u32 {
        self.transition_calls
    }

    fn count(&mut self) {
        self.calls = self.calls.saturating_add(1);
    }

    fn observation(
        &self,
        class: crate::recovery::ports::ObservationClass,
        integrity: neural_stream_memory_ir_core::recovery::IntegrityFacts,
    ) -> crate::recovery::ports::BackupObservation {
        crate::recovery::ports::BackupObservation {
            backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(
                super::sample::identity(0x21),
            ),
            adapter_identity: format!("{}.backup", class.label()),
            observation_class: class,
            created_at: super::sample::now().saturating_add(1),
            integrity,
            observed_bytes: 4_096,
        }
    }
}
