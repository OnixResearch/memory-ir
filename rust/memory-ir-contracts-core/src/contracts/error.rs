/// Deterministic payload-contract rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PayloadError {
    /// A required text field is empty or exceeds its bound.
    InvalidText {
        /// Rejected field.
        field: &'static str,
    },
    /// A bounded collection is empty or exceeds its bound, or its entries repeat
    /// a value or bind one identity to two families; or a family-specific field
    /// is missing where required or present where not allowed, as when a latent
    /// encoding names an activation or a latent encoding as a source.
    InvalidCollection {
        /// Rejected field.
        field: &'static str,
    },
    /// A payload reference or attachment identity, the identity of a reference
    /// to resolve, a migration predecessor or new-content identity, or a
    /// compatibility policy identity is the all-zero absent identity.
    MissingIdentity,
    /// A reference role does not match the family contract.
    ReferenceRoleMismatch {
        /// Required role.
        expected: super::model::ReferenceRole,
        /// Supplied role.
        observed: super::model::ReferenceRole,
    },
    /// A reference family does not match the family contract.
    ReferenceFamilyMismatch {
        /// Required family.
        expected: super::model::ArtifactFamily,
        /// Supplied or resolved family.
        observed: super::model::ArtifactFamily,
    },
    /// Resolved bytes do not match the content-bound reference.
    ReferenceIdentityMismatch,
    /// The payload family does not match the requested family.
    PayloadFamilyMismatch {
        /// Requested family.
        expected: super::model::ArtifactFamily,
        /// Admitted payload family.
        observed: super::model::ArtifactFamily,
    },
    /// A schema version is zero, which names no schema generation, or is absent
    /// from the explicit policy.
    UnknownVersion {
        /// Payload family.
        family: super::model::ArtifactFamily,
        /// Unknown schema generation.
        version: u16,
    },
    /// A read, write or migration is not admitted by policy.
    CompatibilityRejected,
    /// No reviewed semantic mapping admits the requested migration: none is
    /// named, or its identity is the all-zero absent identity.
    MigrationMappingMissing,
    /// Migration would overwrite the predecessor identity.
    DestructiveMigration,
    /// Rollback does not target the immutable predecessor.
    InvalidRollbackTarget,
}
