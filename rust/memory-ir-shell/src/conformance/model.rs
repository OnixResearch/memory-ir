/// One observed canonical payload projection.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct FamilyFixtureRow {
    /// Stable artifact-family label.
    pub family: String,
    /// Family schema generation.
    pub schema_version: u16,
    /// Exact Kamacite nominal family identity.
    pub family_identity_blake3: String,
    /// BLAKE3 of canonical packed Preserves bytes.
    pub canonical_preserves_blake3: String,
    /// Whether a second projection produced identical canonical bytes.
    pub replay_identical: bool,
    /// Whether canonical verification completed.
    pub canonical_projection_observed: bool,
    /// Whether the canonical identity is that of the packed Preserves bytes and
    /// the one the receipt records, while the inspection identity is that of
    /// the exact JSON bytes.
    pub json_noncanonical: bool,
}

/// Explicit compatibility-policy observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CompatibilityFixture {
    /// Known historical versions can be read.
    pub known_read_admitted: bool,
    /// Current versions can be written.
    pub current_write_admitted: bool,
    /// Reviewed mappings can be migrated.
    pub mapped_migration_admitted: bool,
    /// Unknown source versions fail closed.
    pub unknown_source_rejected: bool,
    /// Unknown target versions fail closed.
    pub unknown_target_rejected: bool,
    /// Unmapped migrations fail closed.
    pub unmapped_migration_rejected: bool,
}

/// Observed pure migration-plan facts.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct MigrationFixture {
    /// Source schema generation.
    pub source_version: u16,
    /// Target schema generation.
    pub target_version: u16,
    /// Immutable predecessor identity.
    pub predecessor_blake3: String,
    /// New canonical content identity supplied by the shell.
    pub new_content_blake3: String,
    /// Reviewed semantic mapping identity.
    pub mapping_blake3: String,
    /// Exact rollback target.
    pub rollback_blake3: String,
    /// Whether the predecessor and rollback target are identical.
    pub rollback_exact: bool,
    /// Whether the migration kept a distinct new content identity.
    pub non_destructive: bool,
}

/// Aggregate fixture output used by the repository evidence shell.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PayloadFixtureOutput {
    /// Fixture schema.
    pub schema: &'static str,
    /// Exact reviewed Kamacite revision.
    pub kamacite_revision: &'static str,
    /// Reviewed compatibility policy identity.
    pub policy_blake3: String,
    /// One row for each payload family.
    pub families: Vec<FamilyFixtureRow>,
    /// Number of observed families.
    pub family_count: u16,
    /// Compatibility observations.
    pub compatibility: CompatibilityFixture,
    /// Migration-plan observations.
    pub migration: MigrationFixture,
    /// True only when all bounded controls pass.
    pub all_passed: bool,
    /// Always false: this fixture performs no protected effect.
    pub protected_effect_executed: bool,
    /// Always false: schema conformance grants no persistence authority.
    pub persistence_authorized: bool,
    /// Always false: schema conformance grants no promotion authority.
    pub promotion_authorized: bool,
    /// Always false: JSON is an inspection projection only.
    pub json_is_canonical_authority: bool,
    /// Explicit limits on the fixture's claims.
    pub non_claims: Vec<&'static str>,
}
