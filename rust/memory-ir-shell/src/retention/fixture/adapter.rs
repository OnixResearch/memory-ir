//! Injected retention adapters with exact call accounting.
//!
//! The harness observes what the flow requests. It never reports a deletion it
//! did not perform, and it records every receipt the flow persists.

mod effects;

/// Exact adapter identities reported by the harness.
pub(super) const FENCE_ADAPTER: &str = "neural-stream.retention.route-fence.v1";
pub(super) const DISABLE_ADAPTER: &str = "neural-stream.retention.disable.v1";
pub(super) const REMOVAL_ADAPTER: &str = "neural-stream.retention.location-removal.v1";
pub(super) const WITHDRAWAL_ADAPTER: &str = "neural-stream.retention.source-withdrawal.v1";

/// Independently held source publication state in the fixture adapter.
struct Source {
    artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    is_withdrawal_permitted: bool,
    authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
}

/// Fault injected at the eligibility effect boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Withdrawal {
    /// Commit the authorized transition and read back source state.
    Observed,
    /// Refuse the transition; the source remains eligible.
    #[cfg(test)]
    Failed,
    /// The adapter cannot tell whether a transition occurred.
    #[cfg(test)]
    Unknown,
}

/// Configured removal behaviour for one scenario.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Removal {
    /// Observe a successful removal.
    Succeeded,
    /// Observe a failure. The payload may remain.
    Failed,
    /// Cannot determine the outcome. The payload may remain.
    Uncertain,
    /// No adapter is bound. The payload may remain.
    Unbound,
    /// The port itself fails. The effect may have occurred.
    Timeout,
}

/// Injected adapters with call accounting for one scenario.
pub(super) struct Harness {
    removal: Removal,
    target: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    is_fenced: bool,
    is_disabled: bool,
    fence_calls: u32,
    disable_calls: u32,
    removal_calls: u32,
    withdrawal_calls: u32,
    withdrawal: Withdrawal,
    source: Option<Source>,
    receipts: Vec<crate::retention::Receipt>,
    #[cfg(test)]
    replay_lookup_effect: Option<ReplayLookupEffect>,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) enum ReplayLookupEffect {
    Fence,
    Disable,
    Withdrawal,
    Removal,
}

impl Harness {
    /// Create one harness with the supplied removal behaviour.
    ///
    /// A target restricts the configured behaviour to one location. Every
    /// other location observes a successful removal.
    pub(super) const fn new(
        removal: Removal,
        target: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    ) -> Self {
        Self {
            removal,
            target,
            is_fenced: true,
            is_disabled: true,
            fence_calls: 0,
            disable_calls: 0,
            removal_calls: 0,
            withdrawal_calls: 0,
            withdrawal: Withdrawal::Observed,
            source: None,
            receipts: Vec::new(),
            #[cfg(test)]
            replay_lookup_effect: None,
        }
    }

    #[cfg(test)]
    pub(super) fn with_replay_lookup_effect(mut self, effect: ReplayLookupEffect) -> Self {
        self.replay_lookup_effect = Some(effect);
        self
    }

    /// Bind independently held source state before applying a scenario.
    pub(super) fn with_source(
        mut self,
        facts: &neural_stream_memory_ir_core::retention::Request,
    ) -> Self {
        self.source = facts.authority.map(|authority| Source {
            artifact_id: facts.artifact_id.clone(),
            content_identity: facts.content_identity,
            policy_identity: facts.policy.policy_identity,
            is_withdrawal_permitted: facts.policy.withdraw_on_expiry,
            authority_decision: authority.decision_identity,
            status: facts.status,
        });
        self
    }

    /// Select a real transition, refusal, or uncertain adapter outcome.
    #[cfg(test)]
    pub(super) fn with_withdrawal(mut self, behaviour: Withdrawal) -> Self {
        self.withdrawal = behaviour;
        self
    }

    /// Observe the current status held by the adapter, not a planned status.
    pub(super) fn source_status(
        &self,
    ) -> Option<neural_stream_memory_ir_contracts_core::ArtifactStatus> {
        self.source.as_ref().map(|source| source.status)
    }

    /// Return the outbound transition call count.
    pub(super) const fn withdrawal_calls(&self) -> u32 {
        self.withdrawal_calls
    }

    /// Return the observed fence call count.
    pub(super) const fn fence_calls(&self) -> u32 {
        self.fence_calls
    }

    /// Return the observed disable call count.
    pub(super) const fn disable_calls(&self) -> u32 {
        self.disable_calls
    }

    /// Return the observed location removal call count.
    pub(super) const fn removal_calls(&self) -> u32 {
        self.removal_calls
    }
}
