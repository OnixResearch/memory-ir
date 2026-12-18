/// Learned-memory shell failure.
#[derive(Debug)]
pub enum Error {
    /// Deterministic core rejection.
    Core(neural_stream_memory_ir_core::patch::PatchError),
    /// Proposer adapter failed before a core decision.
    ProposalAdapter(&'static str),
    /// Adapter family did not match the admitted request.
    FamilyMismatch,
    /// Adapter changed the immutable parent epoch.
    ParentMismatch,
    /// Adapter returned more operations than the admitted request's operation limit.
    OperationLimitExceeded,
    /// Adapter targeted a family outside the admitted request's available families.
    TargetFamilyUnavailable,
    /// External promotion adapter failed.
    PromotionAdapter(&'static str),
    /// Observed promotion did not match the approved plan.
    PromotionObservationMismatch,
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Core(error) => write!(formatter, "core patch rejection: {error:?}"),
            Self::ProposalAdapter(message) => write!(formatter, "proposal adapter: {message}"),
            Self::FamilyMismatch => formatter.write_str("proposal family mismatch"),
            Self::ParentMismatch => formatter.write_str("proposal parent mismatch"),
            Self::OperationLimitExceeded => {
                formatter.write_str("proposal operation limit exceeded")
            }
            Self::TargetFamilyUnavailable => {
                formatter.write_str("proposal target family unavailable")
            }
            Self::PromotionAdapter(message) => write!(formatter, "promotion adapter: {message}"),
            Self::PromotionObservationMismatch => {
                formatter.write_str("promotion observation mismatch")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<neural_stream_memory_ir_core::patch::PatchError> for Error {
    fn from(error: neural_stream_memory_ir_core::patch::PatchError) -> Self {
        Self::Core(error)
    }
}
