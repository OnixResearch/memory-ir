type TestResult = Result<(), neural_stream_memory_ir_shell::kamacite::error::Failure>;

#[test]
fn bounded_fixture_covers_all_families_and_denies_external_authority() -> TestResult {
    let first = neural_stream_memory_ir_shell::conformance::evaluate()?;
    let replay = neural_stream_memory_ir_shell::conformance::evaluate()?;
    assert_eq!(first, replay);
    assert_eq!(first.family_count, 14);
    assert_eq!(first.families.len(), 14);
    // Each family projects under its own nominal family identity.
    let identities: std::collections::BTreeSet<&str> = first
        .families
        .iter()
        .map(|row| row.family_identity_blake3.as_str())
        .collect();
    assert_eq!(identities.len(), 14);
    assert!(first.families.iter().all(|row| {
        row.schema_version == 1
            && row.replay_identical
            && row.canonical_projection_observed
            && row.json_noncanonical
    }));
    assert!(first.all_passed);
    assert!(first.compatibility.known_read_admitted);
    assert!(first.compatibility.current_write_admitted);
    assert!(first.compatibility.mapped_migration_admitted);
    assert!(first.compatibility.unknown_source_rejected);
    assert!(first.compatibility.unknown_target_rejected);
    assert!(first.compatibility.unmapped_migration_rejected);
    assert!(first.migration.rollback_exact);
    assert!(first.migration.non_destructive);
    assert!(!first.protected_effect_executed);
    assert!(!first.persistence_authorized);
    assert!(!first.promotion_authorized);
    assert!(!first.json_is_canonical_authority);
    Ok(())
}
