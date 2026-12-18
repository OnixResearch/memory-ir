/// Bounded records and binding observed from one outbound adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScanObservation {
    /// Exact snapshot and query binding observed by the adapter.
    pub binding: neural_stream_memory_ir_query_core::query::Binding,
    /// Bounded records returned by the adapter.
    pub records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    /// Exact adapter identity.
    pub adapter_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the adapter claims its bounded source enumeration completed.
    pub complete: bool,
}

/// Application-owned repository query port.
pub trait RepositoryPort {
    /// Enumerate authoritative records for one immutable epoch.
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<ScanObservation, super::issue::OperationFailure>;

    /// Return an optional index or cache observation for the same plan.
    fn accelerated_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<ScanObservation>, super::issue::OperationFailure>;
}

/// Record one bounded query receipt after all represented observations occur.
pub trait ReceiptPort {
    /// Persist one observed receipt.
    fn record(
        &mut self,
        receipt: &super::evidence::Receipt,
    ) -> Result<(), super::issue::OperationFailure>;
}
