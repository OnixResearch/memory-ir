const FAMILIES: [neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily; 14] = [
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Hypothesis,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingSet,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation,
    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::LatentEncoding,
];

fn digest(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

fn policy() -> Result<
    neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let mut rules: Vec<neural_stream_memory_ir_contracts_core::contracts::VersionRule> = FAMILIES
        .iter()
        .map(
            |family| neural_stream_memory_ir_contracts_core::contracts::VersionRule {
                family: *family,
                version: 1,
                readable: true,
                writable: *family
                    != neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                migrate_to: if *family
                    == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
                {
                    vec![2]
                } else {
                    Vec::new()
                },
            },
        )
        .collect();
    debug_assert_eq!(rules.len(), 14);
    rules.push(
        neural_stream_memory_ir_contracts_core::contracts::VersionRule {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            version: 2,
            readable: true,
            writable: true,
            migrate_to: Vec::new(),
        },
    );
    debug_assert_eq!(rules.len(), 15);
    neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy::admit_compatibility_policy(
        super::sample::identity(50),
        rules,
    )
}

fn decide(
    policy: &neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy,
    operation: neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation,
    source_version: u16,
    target_version: Option<u16>,
) -> neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision {
    policy.decide_compatibility(
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityRequest {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            operation,
            source_version,
            target_version,
        },
    )
}

pub(crate) fn compatibility(
    policy: &neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy,
) -> super::model::CompatibilityFixture {
    super::model::CompatibilityFixture {
        known_read_admitted: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Read,
            1,
            None,
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Read,
        current_write_admitted: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Write,
            2,
            None,
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Write,
        mapped_migration_admitted: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Migrate,
            1,
            Some(2),
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Migrate,
        unknown_source_rejected: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Read,
            99,
            None,
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Reject(
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityRejection::UnknownSourceVersion,
        ),
        unknown_target_rejected: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Migrate,
            1,
            Some(99),
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Reject(
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityRejection::UnknownTargetVersion,
        ),
        unmapped_migration_rejected: decide(
            policy,
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Migrate,
            2,
            Some(1),
        ) == neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Reject(
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityRejection::MigrationNotMapped,
        ),
    }
}

fn migration(
    policy: &neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy,
    source: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
) -> Result<
    super::model::MigrationFixture,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let predecessor = super::sample::identity(60);
    let new_content = super::sample::identity(61);
    let mapping = super::sample::identity(62);
    debug_assert_ne!(predecessor, new_content);
    debug_assert_ne!(mapping, predecessor);
    let plan = neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(
        neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
            policy,
            source,
            target_version: 2,
            predecessor_content_identity: predecessor,
            new_content_identity: new_content,
            mapping_identity: Some(mapping),
            rollback_target: predecessor,
        },
    )?;
    Ok(super::model::MigrationFixture {
        source_version: plan.source_version(),
        target_version: plan.target_version(),
        predecessor_blake3: digest(plan.predecessor().content_identity()),
        new_content_blake3: digest(plan.new_content_identity()),
        mapping_blake3: digest(plan.mapping_identity()),
        rollback_blake3: digest(plan.rollback_target()),
        rollback_exact: plan.rollback_target() == plan.predecessor().content_identity(),
        non_destructive: plan.new_content_identity() != plan.predecessor().content_identity(),
    })
}

fn project(
    payload: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<super::model::FamilyFixtureRow, crate::kamacite::error::Failure> {
    let first = crate::kamacite::families::project_payload(payload, policy_identity)?;
    let replay = crate::kamacite::families::project_payload(payload, policy_identity)?;
    crate::kamacite::families::verify_payload_projection(&first.canonical_preserves, payload)?;
    Ok(super::model::FamilyFixtureRow {
        family: first.value.family.clone(),
        schema_version: first.value.schema_version,
        family_identity_blake3: first.value.family_identity.hex.clone(),
        canonical_preserves_blake3: blake3::hash(&first.canonical_preserves)
            .to_hex()
            .to_string(),
        replay_identical: first.canonical_preserves == replay.canonical_preserves,
        canonical_projection_observed: first.receipt.canonical_projection_observed,
        json_noncanonical: is_json_noncanonical(&first),
    })
}

/// True only when JSON stays an inspection projection: the canonical identity
/// is that of the packed Preserves bytes and is the one the receipt records,
/// while the inspection identity is that of the exact JSON bytes, so JSON with
/// its keys in another order has another identity and replaces neither.
pub(crate) fn is_json_noncanonical(
    projection: &crate::kamacite::families::PayloadProjectionArtifacts,
) -> bool {
    let canonical = projection.canonical_identity.to_wire();
    let recorded = &projection.receipt.canonical_identity;
    projection.canonical_identity
        == kamacite_core::CanonicalValueIdentity::compute(&projection.canonical_preserves)
        && recorded.domain == canonical.domain.to_string()
        && recorded.algorithm == canonical.algorithm
        && recorded.hex == canonical.hex.as_str()
        && projection.inspection_identity
            == kamacite_core::ProjectionIdentity::compute(&projection.inspection_json)
}

pub(crate) fn fixture_passes(
    families: &[super::model::FamilyFixtureRow],
    compatibility: &super::model::CompatibilityFixture,
    migration: &super::model::MigrationFixture,
) -> bool {
    covers_each_family_once(families)
        && families.iter().all(|row| {
            row.schema_version == 1
                && row.replay_identical
                && row.canonical_projection_observed
                && row.json_noncanonical
        })
        && compatibility.known_read_admitted
        && compatibility.current_write_admitted
        && compatibility.mapped_migration_admitted
        && compatibility.unknown_source_rejected
        && compatibility.unknown_target_rejected
        && compatibility.unmapped_migration_rejected
        && migration.rollback_exact
        && migration.non_destructive
}

/// True only when the rows name every payload family exactly once, by label.
fn covers_each_family_once(rows: &[super::model::FamilyFixtureRow]) -> bool {
    rows.len() == FAMILIES.len()
        && FAMILIES.iter().all(|family| {
            let label = crate::kamacite::map::family_label(*family);
            rows.iter().any(|row| row.family == label)
        })
}

/// Execute the bounded payload and migration fixture without external effects.
pub fn evaluate() -> Result<super::model::PayloadFixtureOutput, crate::kamacite::error::Failure> {
    let policy = policy()?;
    let payloads = super::sample::all_payloads()?;
    debug_assert_eq!(payloads.len(), 14);
    debug_assert_eq!(policy.rules().len(), 15);
    let families: Vec<super::model::FamilyFixtureRow> = payloads
        .iter()
        .map(|payload| project(payload, policy.identity()))
        .collect::<Result<_, _>>()?;
    let compatibility = compatibility(&policy);
    let migration = migration(&policy, &payloads[0])?;
    let family_count = u16::try_from(families.len()).map_err(|_| {
        neural_stream_memory_ir_contracts_core::contracts::PayloadError::InvalidCollection {
            field: "fixture.families",
        }
    })?;
    let is_all_passed = fixture_passes(&families, &compatibility, &migration);
    Ok(super::model::PayloadFixtureOutput {
        schema: "neural-stream.memory-payload-fixture.v1",
        kamacite_revision: crate::kamacite::model::REVISION,
        policy_blake3: digest(policy.identity()),
        families,
        family_count,
        compatibility,
        migration,
        all_passed: is_all_passed,
        protected_effect_executed: false,
        persistence_authorized: false,
        promotion_authorized: false,
        json_is_canonical_authority: false,
        non_claims: vec![
            "payload conformance does not prove truth or usefulness",
            "the fixture does not persist migrate promote or execute artifacts",
            "JSON inspection does not define canonical interchange identity",
        ],
    })
}
