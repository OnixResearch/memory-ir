/// Exact consumer and native request scope. These identities grant no authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    /// Complete canonical training request.
    pub training: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Owner-derived native interchange request identity.
    pub invocation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Admitted executable content, distinct from a service label.
    pub executable: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected builder cohort.
    pub builder: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected worker instance.
    pub worker: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected store instance and mapping.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Closed output roles for the first consumer cohort.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// Opaque tensor-format bytes, not an interpreted or verified tensor.
    Tensor,
    /// Opaque training transcript bytes, not an evaluation result.
    Transcript,
}

/// Native status retained without a generic process-success conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Build products exist, but their contents still need admission.
    Success,
    /// Observed native build failure.
    Failed,
    /// Native cancellation, not a successful materialization.
    Cancelled,
    /// Native timeout, with no inferred cleanup or retry safety.
    TimedOut,
    /// Native outcome remains unknown.
    Unknown,
}

/// Cache provenance remains distinct from a fresh native build.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cache {
    /// No cache use reported.
    None,
    /// Local cache source identity.
    Local(neural_stream_memory_ir_contracts_core::ContentIdentity),
    /// Substitution source identity.
    Substitution(neural_stream_memory_ir_contracts_core::ContentIdentity),
}

/// Advertised product reference, not observed contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Product {
    /// Consumer-owned output interpretation role.
    pub role: Role,
    /// BLAKE3 identity of complete opaque product bytes in this cohort.
    pub artifact: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Actual product store reported by the producer.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Domain projection of an owner-validated native interchange observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Owner-derived observation identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact native request.
    pub invocation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reported builder, not the consumer's expected value.
    pub builder: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reported worker.
    pub worker: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reported store.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Native build status.
    pub outcome: Outcome,
    /// Native cache source and kind.
    pub cache: Cache,
    /// Native receipt, absent only for unknown outcomes.
    pub receipt: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// At most two advertised products, in role order, each in the expected store
    /// with a present artifact. Only a success must advertise both roles.
    pub products: alloc::vec::Vec<Product>,
}

/// Deterministic rejection. Infrastructure failures belong outside the core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Zero or changed expected identities.
    InvalidScope,
    /// Missing, unverified, or differently bound execution evidence.
    WitnessMismatch,
    /// Presented records differ from the independently authenticated records.
    RecordMismatch,
    /// Product identities do not denote complete opaque bytes in this cohort.
    ProductIdentityKind,
    /// Current output-read authority is denied or differently scoped.
    AuthorityDenied,
    /// Authority was observed before planning, is future-dated or expired, or
    /// presents the plan's readiness decision with another expiry than the
    /// planning one.
    AuthorityTime,
    /// Native observation is malformed or covers a different scope.
    ObservationMismatch,
    /// Output roles, product stores, or artifact identities differ from the
    /// consumer contract, whatever the native outcome.
    ProductMismatch,
    /// Returned contents do not match the advertised artifact.
    ContentMismatch,
    /// A product is empty or exceeds its admitted byte ceiling.
    ResourceLimit,
    /// Evidence or authority changed while contents were read.
    ContextChanged,
    /// Failure observations cannot admit product contents.
    NotSuccessful,
}

pub(super) fn present(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() != [0; 32]
}
