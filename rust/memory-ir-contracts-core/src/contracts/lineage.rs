/// Complete explicit input for one migration decision.
pub struct MigrationRequest<'a> {
    /// Reviewed compatibility policy.
    pub policy: &'a super::policy::CompatibilityPolicy,
    /// Admitted source payload.
    pub source: &'a super::families::MemoryPayload,
    /// Target schema generation.
    pub target_version: u16,
    /// Identity of immutable source canonical bytes.
    pub predecessor_content_identity: crate::types::ContentIdentity,
    /// Identity that the shell has computed for new canonical bytes.
    pub new_content_identity: crate::types::ContentIdentity,
    /// Reviewed semantic mapping identity; the all-zero digest names none.
    pub mapping_identity: Option<crate::types::ContentIdentity>,
    /// Exact rollback target, which must equal the predecessor identity.
    pub rollback_target: crate::types::ContentIdentity,
}

/// Pure non-destructive migration effect plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationPlan {
    family: super::model::ArtifactFamily,
    source_version: u16,
    target_version: u16,
    predecessor: super::model::ArtifactReference,
    new_content_identity: crate::types::ContentIdentity,
    mapping_identity: crate::types::ContentIdentity,
    rollback_target: crate::types::ContentIdentity,
}

impl MigrationPlan {
    /// Return the migrated payload family.
    #[must_use]
    pub const fn family(&self) -> super::model::ArtifactFamily {
        self.family
    }

    /// Return the immutable source schema generation.
    #[must_use]
    pub const fn source_version(&self) -> u16 {
        self.source_version
    }

    /// Return the requested target schema generation.
    #[must_use]
    pub const fn target_version(&self) -> u16 {
        self.target_version
    }

    /// Return the content-bound predecessor link.
    #[must_use]
    pub const fn predecessor(&self) -> &super::model::ArtifactReference {
        &self.predecessor
    }

    /// Return the shell-supplied identity for new canonical bytes.
    #[must_use]
    pub const fn new_content_identity(&self) -> crate::types::ContentIdentity {
        self.new_content_identity
    }

    /// Return the reviewed semantic mapping identity.
    #[must_use]
    pub const fn mapping_identity(&self) -> crate::types::ContentIdentity {
        self.mapping_identity
    }

    /// Return the immutable rollback target.
    #[must_use]
    pub const fn rollback_target(&self) -> crate::types::ContentIdentity {
        self.rollback_target
    }
}

/// Plan a migration without reading or rewriting historical bytes itself; the
/// policy must enable the migration.
pub fn plan_payload_migration(
    request: MigrationRequest<'_>,
) -> Result<MigrationPlan, super::error::PayloadError> {
    let predecessor_identity = request.predecessor_content_identity;
    // The plan binds the predecessor and the new bytes: the all-zero digest is
    // the absent identity and names neither.
    if super::invariants::is_zero(predecessor_identity)
        || super::invariants::is_zero(request.new_content_identity)
    {
        return Err(super::error::PayloadError::MissingIdentity);
    }
    if request.new_content_identity == predecessor_identity {
        return Err(super::error::PayloadError::DestructiveMigration);
    }
    if request.rollback_target != predecessor_identity {
        return Err(super::error::PayloadError::InvalidRollbackTarget);
    }
    // A mapping bound to no bytes is no reviewed mapping.
    let mapping_identity = request
        .mapping_identity
        .filter(|identity| !super::invariants::is_zero(*identity))
        .ok_or(super::error::PayloadError::MigrationMappingMissing)?;
    require_migration_compatibility(&request)?;
    debug_assert_ne!(request.new_content_identity, predecessor_identity);
    debug_assert_eq!(request.rollback_target, predecessor_identity);
    Ok(MigrationPlan {
        family: request.source.family(),
        source_version: request.source.schema_version(),
        target_version: request.target_version,
        predecessor: super::model::ArtifactReference::bind(
            super::model::ReferenceRole::Predecessor,
            request.source.family(),
            predecessor_identity,
        ),
        new_content_identity: request.new_content_identity,
        mapping_identity,
        rollback_target: request.rollback_target,
    })
}

pub(crate) fn require_migration_compatibility(
    request: &MigrationRequest<'_>,
) -> Result<(), super::error::PayloadError> {
    let decision = request
        .policy
        .decide_compatibility(super::policy::CompatibilityRequest {
            family: request.source.family(),
            operation: super::policy::CompatibilityOperation::Migrate,
            source_version: request.source.schema_version(),
            target_version: Some(request.target_version),
        });
    if decision == super::policy::CompatibilityDecision::Migrate {
        Ok(())
    } else {
        Err(super::error::PayloadError::CompatibilityRejected)
    }
}
