/// Content identity of one complete immutable repository epoch.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EpochIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl EpochIdentity {
    /// Wrap a shell-verified content digest.
    #[must_use]
    pub const fn from_content(
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self(identity)
    }

    /// Return the underlying content identity.
    #[must_use]
    pub const fn content_identity(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.0
    }
}

/// Stable identity of one transaction attempt.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TransactionIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl TransactionIdentity {
    /// Wrap a caller-supplied transaction identity.
    #[must_use]
    pub const fn from_content(
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self(identity)
    }

    /// Return the underlying identity.
    #[must_use]
    pub const fn content_identity(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.0
    }
}

/// Stable identity used to coalesce exact retries.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct IdempotencyIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl IdempotencyIdentity {
    /// Wrap a caller-supplied idempotency identity.
    #[must_use]
    pub const fn from_content(
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self(identity)
    }

    /// Return the underlying identity.
    #[must_use]
    pub const fn content_identity(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.0
    }
}

/// Content identity of the complete canonical transaction request.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RequestIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl RequestIdentity {
    /// Wrap the shell-verified request digest.
    #[must_use]
    pub const fn from_content(
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self(identity)
    }

    /// Return the underlying content identity.
    #[must_use]
    pub const fn content_identity(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.0
    }
}
