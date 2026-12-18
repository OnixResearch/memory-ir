/// Pinned Valence cohort used for redaction evidence linkage.
pub const VALENCE_REVISION: &str = "5f1c2ba5072c6f9622fa59b1af20502985f569fd";
/// Exact application adapter identity for Valence-linked redaction evidence.
pub const VALENCE_REDACTION_ADAPTER: &str =
    "neural-stream.valence-redaction-linkage.v1@5f1c2ba5072c6f9622fa59b1af20502985f569fd";

/// Observed quarantine result from an outbound adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuarantineObservation {
    /// Admission command identity observed by the adapter.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Raw content identity stored outside retrieval.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Quarantine record identity.
    pub quarantine_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact adapter identity.
    pub adapter_identity: String,
    /// Whether the adapter observed durable quarantine storage.
    pub stored: bool,
    /// Must remain false for a successful quarantine result.
    pub retrieval_exposed: bool,
}

/// Observed output from a bounded redaction adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedactionObservation {
    /// Raw source content identity consumed by the adapter.
    pub source_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Replacement canonical content identity.
    pub redacted_content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete replacement admission identity computed by the shell.
    pub redacted_admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Replacement retry identity computed by the shell.
    pub redacted_idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of the observed redaction operation.
    pub redaction_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Family-validated replacement payload.
    pub redacted_payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    /// Exact redaction adapter identity.
    pub adapter_identity: String,
    /// Whether information loss was observed.
    pub information_loss: bool,
    /// Whether the adapter made raw input retrievable.
    pub raw_retrieval_exposed: bool,
}

/// Store raw input outside retrieval before any redaction or publication.
pub trait QuarantinePort {
    /// Execute one quarantine plan and return only observed facts.
    fn quarantine(
        &mut self,
        plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<QuarantineObservation, super::issue::OperationFailure>;
}

/// Redact one quarantined input through a bounded external adapter.
pub trait RedactionPort {
    /// Execute redaction and return a replacement that must be re-admitted.
    fn redact(
        &mut self,
        command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        quarantine: &QuarantineObservation,
    ) -> Result<RedactionObservation, super::issue::OperationFailure>;
}

/// Record a bounded admission receipt after represented observations occur.
pub trait AdmissionReceiptPort {
    /// Persist exactly one admission receipt.
    fn record_admission_receipt(
        &mut self,
        receipt: &super::evidence::AdmissionReceipt,
    ) -> Result<(), super::issue::OperationFailure>;
}
