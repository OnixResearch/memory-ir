/// Complete application request after inbound transport mapping.
pub struct AdmissionRequest {
    /// Transport-neutral domain command.
    pub command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    /// Reviewed deterministic admission policy.
    pub policy: neural_stream_memory_ir_core::admission::Policy,
    /// Shell-generated versioned repository request facts.
    pub repository: super::super::repository::VersionedWriteContext,
    /// Exact inbound adapter identity retained in receipts.
    pub inbound_adapter: String,
    /// Only the validated summary-lineage operation may supply canonical bytes.
    pub(super) canonical: Option<crate::commit::CanonicalWrite>,
}

impl AdmissionRequest {
    /// Construct an ordinary admission without a derived-summary byte batch.
    pub const fn new(
        command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        policy: neural_stream_memory_ir_core::admission::Policy,
        repository: super::super::repository::VersionedWriteContext,
        inbound_adapter: String,
    ) -> Self {
        Self {
            command,
            policy,
            repository,
            inbound_adapter,
            canonical: None,
        }
    }

    pub(crate) fn with_canonical(mut self, write: crate::commit::CanonicalWrite) -> Self {
        self.canonical = Some(write);
        self
    }
}
