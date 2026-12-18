//! Typed identities that keep recovery roles distinct.
//!
//! Each identity wraps one shell-verified content digest. The distinct newtypes
//! prevent a backup, replica, writer, fencing, copy, or restore identity from
//! being supplied where a different role is required.

/// Content identity of one complete backup copy.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BackupIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl BackupIdentity {
    /// Wrap a shell-verified backup identity.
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

/// Identity of one isolated restore attempt.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RestoreIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl RestoreIdentity {
    /// Wrap a caller-supplied restore identity.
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

/// Identity of one read-only replica.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReplicaIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl ReplicaIdentity {
    /// Wrap an observed replica identity.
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

/// Identity of the single authorized repository writer.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct WriterIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl WriterIdentity {
    /// Wrap an observed writer identity.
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

/// Identity of one observed writer-fencing result.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct FencingIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl FencingIdentity {
    /// Wrap an adapter-observed fencing identity.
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

/// Identity of one enumerated backup or replica copy.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CopyIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl CopyIdentity {
    /// Wrap an enumerated copy identity.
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

/// Identity of the encryption key bound by one backup manifest.
///
/// It is an identity only. No key material, wrapped key, or provider handle
/// enters this core.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct KeyIdentity(neural_stream_memory_ir_contracts_core::ContentIdentity);

impl KeyIdentity {
    /// Wrap an observed key identity.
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
