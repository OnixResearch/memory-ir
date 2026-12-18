/// Bounded application failure at the repository-query boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OperationFailure {
    /// Pure query policy rejected the request or adapter records.
    Domain(neural_stream_memory_ir_query_core::query::Error),
    /// Authoritative repository adapter failed.
    RepositoryAdapter,
    /// Accelerator adapter failed.
    AcceleratorAdapter,
    /// Adapter binding or completeness observation is invalid.
    ObservationMismatch,
    /// Receipt projection or persistence failed.
    Receipt,
    /// Fixture construction failed.
    Fixture,
}

impl core::fmt::Display for OperationFailure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "repository query failure: {self:?}")
    }
}

impl std::error::Error for OperationFailure {}

impl From<neural_stream_memory_ir_query_core::query::Error> for OperationFailure {
    fn from(value: neural_stream_memory_ir_query_core::query::Error) -> Self {
        Self::Domain(value)
    }
}
