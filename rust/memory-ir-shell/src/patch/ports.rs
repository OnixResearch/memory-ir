/// Outbound port for one replaceable proposer family.
pub trait ProposalPort {
    /// Return only a typed proposal. Private tensors and hidden state stay behind this port.
    fn propose(
        &mut self,
        request: &neural_stream_memory_ir_core::patch::ModelRequest,
    ) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str>;
}

/// Observed result from an external promotion adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromotionObservation {
    /// Candidate observed by the external adapter.
    pub candidate: neural_stream_memory_ir_core::patch::ProposalIdentity,
    /// Parent snapshot observed by the external adapter.
    pub parent_snapshot: neural_stream_memory_ir_core::patch::SnapshotIdentity,
    /// Rollback plan observed by the external adapter.
    pub rollback: neural_stream_memory_ir_core::patch::RollbackIdentity,
    /// Authority decision observed by the external adapter.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External receipt identity.
    pub receipt_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Outbound protected port for an already approved promotion plan.
pub trait PromotionPort {
    /// Execute only the exact plan supplied by the core decision.
    fn promote(
        &mut self,
        plan: &neural_stream_memory_ir_core::patch::PromotionPlan,
    ) -> Result<PromotionObservation, &'static str>;
}
