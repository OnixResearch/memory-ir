/// Declare one fixed-size domain identity type.
macro_rules! identity_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        pub struct $name([u8; 32]);

        impl $name {
            /// Create an identity from caller-supplied bytes.
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }

            /// Return the identity bytes.
            #[must_use]
            pub const fn bytes(self) -> [u8; 32] {
                self.0
            }

            /// Return true when the identity has nonzero material.
            #[must_use]
            pub(crate) const fn is_valid(self) -> bool {
                let mut index = 0;
                while index < self.0.len() {
                    if self.0[index] != 0 {
                        return true;
                    }
                    index += 1;
                }
                false
            }
        }
    };
}

identity_type!(ProtocolIdentity, "Exact identity of one protocol version.");
identity_type!(
    ProjectionIdentity,
    "Exact identity of one projected local set."
);
identity_type!(SessionIdentity, "Exact identity of one bounded session.");
identity_type!(ActorIdentity, "Exact identity of one actor instance.");
identity_type!(LocationIdentity, "Exact identity of one actor location.");
identity_type!(
    CheckpointIdentity,
    "Exact identity of one session checkpoint."
);
identity_type!(MessageTypeIdentity, "Exact identity of one message type.");
identity_type!(
    IdempotencyIdentity,
    "Exact identity of one idempotent delivery."
);
identity_type!(ReceiptIdentity, "Exact identity of one observed receipt.");
identity_type!(
    RuntimeSealIdentity,
    "Exact identity of one runtime authority seal."
);
identity_type!(
    OperationIdentity,
    "Exact identity of one protected operation."
);

/// Monotonic protocol epoch supplied by the runtime authority.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ProtocolEpoch(u64);

impl ProtocolEpoch {
    /// Create a nonzero protocol epoch.
    pub const fn new(value: u64) -> Result<Self, crate::choreography::ProtocolError> {
        if value == 0 {
            Err(crate::choreography::ProtocolError::InvalidEpoch)
        } else {
            Ok(Self(value))
        }
    }

    /// Return the numeric epoch.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Return the next epoch or an overflow error.
    pub const fn successor(self) -> Result<Self, crate::choreography::ProtocolError> {
        match self.0.checked_add(1) {
            Some(value) => Ok(Self(value)),
            None => Err(crate::choreography::ProtocolError::EpochOverflow),
        }
    }
}
