/// Exact ChaosControl source revision used by the protocol campaign.
pub const CHAOSCONTROL_REVISION: &str = "b8c440ea3b19df796542e58e8ee36200e1c3db85";
pub(super) const CAMPAIGN_SEED: u64 = 20_260_904;
pub(super) const FAULT_TICK: u64 = 7;
pub(super) const FAULT_SEQUENCE: u64 = 0;

/// Bounded adapter-protocol simulation of actor replacement and lost acknowledgement.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RecoveryCampaign {
    /// ChaosControl source revision.
    pub chaoscontrol_revision: &'static str,
    /// Deterministic seed.
    pub seed: u64,
    /// Exact fault schedule identity.
    pub schedule_digest: String,
    /// Exact failed actor identity.
    pub failed_actor_identity: String,
    /// Exact starting checkpoint identity.
    pub checkpoint_identity: String,
    /// Exact replacement location identity.
    pub replacement_location_identity: String,
    /// Number of unacknowledged messages replayed.
    pub replay_count: usize,
    /// Number of effect requests replaced by prior observations.
    pub suppressed_effect_count: usize,
    /// Recovered protocol epoch.
    pub next_epoch: u64,
    /// Whether a stale pre-recovery message failed closed.
    pub is_stale_reference_rejected: bool,
    /// Whether the lost acknowledgement caused no repeated effect.
    pub is_observed_effect_not_repeated: bool,
    /// Whether a second exact run reproduced the first run's history and
    /// output bytes and its receipt.
    pub is_deterministic_replay: bool,
    /// Whether changed output produced an output mismatch.
    pub is_changed_output_detected: bool,
    /// ChaosControl adapter-protocol simulation receipt.
    pub receipt: chaoscontrol_sim_core::ProtocolSimulationReceipt,
    /// Whether this campaign grants effect or promotion authority.
    pub has_effect_authority: bool,
    /// Evidence-class non-claim.
    pub non_claim: &'static str,
}

#[derive(serde::Serialize)]
pub(super) struct CampaignHistory<'a> {
    pub seed: u64,
    pub fault: &'a chaoscontrol_sim_core::ProtocolFaultEffect,
    pub failed_actor: &'a str,
    pub checkpoint: &'a str,
    pub pending_messages: usize,
    pub observed_effects: usize,
}

#[derive(serde::Serialize)]
pub(super) struct CampaignOutput {
    pub replay_count: usize,
    pub suppressed_effect_count: usize,
    pub next_epoch: u64,
    pub is_stale_reference_rejected: bool,
    pub is_observed_effect_not_repeated: bool,
}

pub(super) struct PreparedState {
    pub state: neural_stream_memory_ir_core::choreography::SessionState,
    pub ordinary: neural_stream_memory_ir_core::choreography::MessagePlan,
    pub protected: neural_stream_memory_ir_core::choreography::MessagePlan,
}

pub(super) struct FaultPlan {
    pub effect: chaoscontrol_sim_core::ProtocolFaultEffect,
    pub schedule_digest: String,
    pub failed_actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    pub failed_actor_identity: String,
    pub checkpoint_identity: String,
}

pub(super) struct RecoveryOutput {
    pub output: CampaignOutput,
    pub history_bytes: Vec<u8>,
    pub output_bytes: Vec<u8>,
}

/// One exact run of the campaign and the receipt that binds its bytes.
pub(super) struct CampaignRun {
    pub fault: FaultPlan,
    pub recovered: RecoveryOutput,
    pub receipt: chaoscontrol_sim_core::ProtocolSimulationReceipt,
}

#[cfg(test)]
mod tests {
    use super::*;

    // The published campaign seed and scheduled fault tick stay pinned.
    #[test]
    fn campaign_seed_and_fault_timing_are_pinned() {
        assert_eq!(CAMPAIGN_SEED, 20_260_904);
        assert_eq!(FAULT_TICK, 7);
        assert_eq!(FAULT_SEQUENCE, 0);
        assert_eq!(
            CHAOSCONTROL_REVISION,
            "b8c440ea3b19df796542e58e8ee36200e1c3db85"
        );
    }
}
