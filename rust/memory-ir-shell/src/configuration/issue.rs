/// Policy export or consumer-validation failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PolicyLoadError {
    /// Static conformance fixture input is invalid.
    Fixture,
    /// Manifest JSON is malformed or has unknown fields.
    MalformedManifest,
    /// Generated policy JSON is malformed or has unknown fields.
    MalformedPolicy,
    /// Manifest does not name the exact reviewed export cohort.
    ExportContractMismatch,
    /// Generated policy bytes do not match the manifest output identity or length.
    OutputIdentityMismatch,
    /// Generated policy contains an unsupported schema or enum label.
    UnsupportedPolicyValue,
    /// Deterministic core rejected the decoded policy.
    Domain(neural_stream_memory_ir_policy_core::resolution::PolicyError),
    /// A bounded domain text field failed validation.
    InvalidDomainText,
}

impl core::fmt::Display for PolicyLoadError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "memory policy configuration failure: {self:?}")
    }
}

impl std::error::Error for PolicyLoadError {}

impl From<neural_stream_memory_ir_policy_core::resolution::PolicyError> for PolicyLoadError {
    fn from(value: neural_stream_memory_ir_policy_core::resolution::PolicyError) -> Self {
        Self::Domain(value)
    }
}
