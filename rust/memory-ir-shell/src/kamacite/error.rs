/// Adapter-owned error category. Domain rejections remain distinct from codec
/// and transport failures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The typed core rejected the artifact.
    Domain(neural_stream_memory_ir_contracts_core::DomainError),
    /// The payload core rejected family, reference, version, or migration facts,
    /// or the adapter refused an all-zero compatibility-policy identity.
    Payload(neural_stream_memory_ir_contracts_core::contracts::PayloadError),
    /// Supplied source bytes did not match the core caller-verified digest.
    SourceIdentityMismatch {
        /// Digest retained by the typed core.
        expected: String,
        /// Digest observed from the supplied source bytes.
        observed: String,
    },
    /// The source length could not be represented by the bounded wire field.
    SourceLengthUnsupported,
    /// Kamacite rejected encoding, decoding, schema, or canonicality.
    Preserves(String),
    /// The non-canonical JSON inspection projection failed.
    InspectionJson(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Domain(error) => write!(formatter, "Memory IR domain rejection: {error:?}"),
            Self::Payload(error) => write!(formatter, "payload domain rejection: {error:?}"),
            Self::SourceIdentityMismatch { expected, observed } => write!(
                formatter,
                "source digest mismatch: expected {expected}, observed {observed}"
            ),
            Self::SourceLengthUnsupported => {
                formatter.write_str("source length cannot be represented as u64")
            }
            Self::Preserves(message) => write!(formatter, "Kamacite projection failed: {message}"),
            Self::InspectionJson(message) => {
                write!(formatter, "JSON inspection projection failed: {message}")
            }
        }
    }
}

impl std::error::Error for Failure {}

impl From<neural_stream_memory_ir_contracts_core::DomainError> for Failure {
    fn from(value: neural_stream_memory_ir_contracts_core::DomainError) -> Self {
        Self::Domain(value)
    }
}

impl From<neural_stream_memory_ir_contracts_core::contracts::PayloadError> for Failure {
    fn from(value: neural_stream_memory_ir_contracts_core::contracts::PayloadError) -> Self {
        Self::Payload(value)
    }
}

impl From<kamacite_core::PreservesCodecError> for Failure {
    fn from(value: kamacite_core::PreservesCodecError) -> Self {
        Self::Preserves(value.to_string())
    }
}
