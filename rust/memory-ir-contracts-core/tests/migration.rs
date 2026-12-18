type TestResult = Result<(), neural_stream_memory_ir_contracts_core::contracts::PayloadError>;

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn source_payload() -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::admit_evidence(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: 1,
            content: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "evidence.content",
                "source",
            )?,
            inputs: vec![],
            references: vec![],
            evidence_kind: Some(
                neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion,
            ),
            attachment_identity: None,
        },
    )
}

fn policy() -> Result<
    neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::CompatibilityPolicy::admit_compatibility_policy(
        identity(30),
        vec![
            neural_stream_memory_ir_contracts_core::contracts::VersionRule {
                family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                version: 1,
                readable: true,
                writable: false,
                migrate_to: vec![2],
            },
            neural_stream_memory_ir_contracts_core::contracts::VersionRule {
                family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                version: 2,
                readable: true,
                writable: true,
                migrate_to: vec![],
            },
        ],
    )
}

#[test]
fn compatibility_policy_makes_every_outcome_explicit() -> TestResult {
    let policy = policy()?;
    let read = policy.decide_compatibility(
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityRequest {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            operation:
                neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Read,
            source_version: 1,
            target_version: None,
        },
    );
    let write = policy.decide_compatibility(
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityRequest {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            operation:
                neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Write,
            source_version: 2,
            target_version: None,
        },
    );
    let migrate = policy.decide_compatibility(
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityRequest {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            operation:
                neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Migrate,
            source_version: 1,
            target_version: Some(2),
        },
    );
    let unknown = policy.decide_compatibility(
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityRequest {
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            operation:
                neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Read,
            source_version: 99,
            target_version: None,
        },
    );
    assert_eq!(
        read,
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Read
    );
    assert_eq!(
        write,
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Write
    );
    assert_eq!(
        migrate,
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Migrate
    );
    assert_eq!(
        unknown,
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Reject(
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityRejection::UnknownSourceVersion,
        )
    );
    Ok(())
}

#[test]
fn migration_plan_creates_new_identity_and_exact_rollback_lineage() -> TestResult {
    let source = source_payload()?;
    let plan = neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(
        neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
            policy: &policy()?,
            source: &source,
            target_version: 2,
            predecessor_content_identity: identity(31),
            new_content_identity: identity(32),
            mapping_identity: Some(identity(33)),
            rollback_target: identity(31),
        },
    )?;
    assert_eq!(plan.source_version(), 1);
    assert_eq!(plan.target_version(), 2);
    assert_ne!(
        plan.new_content_identity(),
        plan.predecessor().content_identity()
    );
    assert_eq!(
        plan.rollback_target(),
        plan.predecessor().content_identity()
    );
    assert_eq!(
        plan.predecessor().role(),
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Predecessor
    );
    Ok(())
}

#[test]
fn unmapped_destructive_and_wrong_rollback_migrations_fail_closed() -> TestResult {
    let source = source_payload()?;
    let policy = policy()?;
    let request = neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
        policy: &policy,
        source: &source,
        target_version: 1,
        predecessor_content_identity: identity(40),
        new_content_identity: identity(41),
        mapping_identity: Some(identity(42)),
        rollback_target: identity(40),
    };
    assert_eq!(
        neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(request),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::CompatibilityRejected)
    );
    let destructive = neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
        policy: &policy,
        source: &source,
        target_version: 2,
        predecessor_content_identity: identity(40),
        new_content_identity: identity(40),
        mapping_identity: Some(identity(42)),
        rollback_target: identity(40),
    };
    assert_eq!(
        neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(destructive),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::DestructiveMigration)
    );
    let wrong_rollback = neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
        policy: &policy,
        source: &source,
        target_version: 2,
        predecessor_content_identity: identity(40),
        new_content_identity: identity(41),
        mapping_identity: Some(identity(42)),
        rollback_target: identity(43),
    };
    assert_eq!(
        neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(wrong_rollback),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::InvalidRollbackTarget)
    );
    Ok(())
}

// Disabled operations, unknown targets and duplicate rules are explicit rejections.
#[test]
fn disabled_operations_unknown_targets_and_duplicate_rules_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityDecision, CompatibilityOperation, CompatibilityPolicy,
        CompatibilityRejection, CompatibilityRequest, VersionRule,
    };

    let request = |operation, source_version, target_version| CompatibilityRequest {
        family: ArtifactFamily::Evidence,
        operation,
        source_version,
        target_version,
    };
    let policy = policy()?;
    assert_eq!(
        policy.decide_compatibility(request(CompatibilityOperation::Write, 1, None)),
        CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
    );
    let with_readonly = CompatibilityPolicy::admit_compatibility_policy(
        identity(33),
        vec![
            VersionRule {
                family: ArtifactFamily::Evidence,
                version: 1,
                readable: true,
                writable: false,
                migrate_to: vec![2],
            },
            VersionRule {
                family: ArtifactFamily::Evidence,
                version: 2,
                readable: false,
                writable: true,
                migrate_to: vec![],
            },
        ],
    )?;
    assert_eq!(
        with_readonly.decide_compatibility(request(CompatibilityOperation::Read, 2, None)),
        CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
    );
    assert_eq!(
        policy.decide_compatibility(request(CompatibilityOperation::Migrate, 1, Some(99))),
        CompatibilityDecision::Reject(CompatibilityRejection::UnknownTargetVersion)
    );
    assert_eq!(
        policy.decide_compatibility(request(CompatibilityOperation::Migrate, 1, None)),
        CompatibilityDecision::Reject(CompatibilityRejection::UnknownTargetVersion)
    );
    assert_eq!(
        policy.decide_compatibility(CompatibilityRequest {
            family: ArtifactFamily::Episode,
            operation: CompatibilityOperation::Read,
            source_version: 1,
            target_version: None,
        }),
        CompatibilityDecision::Reject(CompatibilityRejection::UnknownSourceVersion)
    );
    assert_eq!(
        policy.decide_compatibility(CompatibilityRequest {
            family: ArtifactFamily::Evidence,
            operation: CompatibilityOperation::Migrate,
            source_version: 1,
            target_version: Some(2),
        }),
        CompatibilityDecision::Migrate
    );
    let duplicate = vec![
        VersionRule {
            family: ArtifactFamily::Evidence,
            version: 1,
            readable: true,
            writable: true,
            migrate_to: vec![],
        },
        VersionRule {
            family: ArtifactFamily::Evidence,
            version: 1,
            readable: true,
            writable: true,
            migrate_to: vec![],
        },
    ];
    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(34), duplicate).err(),
        Some(
            neural_stream_memory_ir_contracts_core::contracts::PayloadError::InvalidCollection {
                field: "compatibility.duplicate_rule",
            }
        )
    );
    let cross_family_target = CompatibilityPolicy::admit_compatibility_policy(
        identity(35),
        vec![
            VersionRule {
                family: ArtifactFamily::Evidence,
                version: 1,
                readable: true,
                writable: true,
                migrate_to: vec![2],
            },
            VersionRule {
                family: ArtifactFamily::Episode,
                version: 2,
                readable: true,
                writable: true,
                migrate_to: vec![],
            },
        ],
    )?;
    assert_eq!(
        cross_family_target.decide_compatibility(CompatibilityRequest {
            family: ArtifactFamily::Evidence,
            operation: neural_stream_memory_ir_contracts_core::contracts::CompatibilityOperation::Migrate,
            source_version: 1,
            target_version: Some(2),
        }),
        neural_stream_memory_ir_contracts_core::contracts::CompatibilityDecision::Reject(
            neural_stream_memory_ir_contracts_core::contracts::CompatibilityRejection::UnknownTargetVersion
        )
    );
    Ok(())
}

// A migration plan must cite its mapping identity; an otherwise admissible
// migration without one is refused.
#[test]
fn a_migration_without_a_mapping_identity_is_refused() -> TestResult {
    let source = source_payload()?;
    let policy = policy()?;
    let request = neural_stream_memory_ir_contracts_core::contracts::MigrationRequest {
        policy: &policy,
        source: &source,
        target_version: 2,
        predecessor_content_identity: identity(50),
        new_content_identity: identity(51),
        mapping_identity: None,
        rollback_target: identity(50),
    };
    assert_eq!(
        neural_stream_memory_ir_contracts_core::contracts::plan_payload_migration(request),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::MigrationMappingMissing)
    );
    Ok(())
}

// The compatibility table is a closed set: empty, over 128 rules, or a repeated
// family/version key is refused before any decision uses it.
#[test]
fn compatibility_table_bounds_and_duplicate_keys_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityPolicy, PayloadError, VersionRule,
    };

    let rule = |version: u16| VersionRule {
        family: ArtifactFamily::Evidence,
        version,
        readable: true,
        writable: true,
        migrate_to: vec![],
    };

    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(31), vec![]),
        Err(PayloadError::InvalidCollection {
            field: "compatibility.rules"
        })
    );

    let crowded: Vec<VersionRule> = (1..=129).map(rule).collect();
    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(31), crowded),
        Err(PayloadError::InvalidCollection {
            field: "compatibility.rules"
        })
    );

    let maximum: Vec<VersionRule> = (1..=128).map(rule).collect();
    let admitted = CompatibilityPolicy::admit_compatibility_policy(identity(31), maximum)?;
    assert_eq!(admitted.rules().len(), 128);

    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(31), vec![rule(9), rule(9)]),
        Err(PayloadError::InvalidCollection {
            field: "compatibility.duplicate_rule"
        })
    );

    // The key is family and version together: the same version may have one rule
    // per family.
    let episode = VersionRule {
        family: ArtifactFamily::Episode,
        ..rule(9)
    };
    let admitted =
        CompatibilityPolicy::admit_compatibility_policy(identity(31), vec![rule(9), episode])?;
    assert_eq!(admitted.rules().len(), 2);
    Ok(())
}

// Admitted version rules have canonical family/version order independent of input.
#[test]
fn compatibility_rules_are_sorted_by_family_and_version() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityPolicy, VersionRule,
    };

    let rule = |version| VersionRule {
        family: ArtifactFamily::Evidence,
        version,
        readable: true,
        writable: true,
        migrate_to: vec![],
    };
    let policy =
        CompatibilityPolicy::admit_compatibility_policy(identity(60), vec![rule(2), rule(1)])?;

    assert_eq!(
        policy
            .rules()
            .iter()
            .map(|rule| rule.version)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    Ok(())
}

// A migration plan binds its predecessor, its new bytes and its mapping, and
// the all-zero digest is the absent identity: an all-zero predecessor (with the
// rollback target that must equal it) or new-content identity is refused as
// missing, and an all-zero mapping is no reviewed mapping. The same request
// with bound identities is planned.
#[test]
fn absent_migration_identities_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        plan_payload_migration, MigrationRequest, PayloadError,
    };

    let source = source_payload()?;
    let policy = policy()?;
    let request = |predecessor: u8, new_content: u8, mapping: u8| MigrationRequest {
        policy: &policy,
        source: &source,
        target_version: 2,
        predecessor_content_identity: identity(predecessor),
        new_content_identity: identity(new_content),
        mapping_identity: Some(identity(mapping)),
        rollback_target: identity(predecessor),
    };

    let plan = plan_payload_migration(request(31, 32, 33))?;
    assert_eq!(
        (
            plan.predecessor().content_identity(),
            plan.new_content_identity(),
            plan.mapping_identity(),
        ),
        (identity(31), identity(32), identity(33))
    );
    assert_eq!(
        plan_payload_migration(request(0, 32, 33)),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        plan_payload_migration(request(31, 0, 33)),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        plan_payload_migration(request(31, 32, 0)),
        Err(PayloadError::MigrationMappingMissing)
    );
    Ok(())
}

// A compatibility policy is reviewed content bound to its identity, and the
// all-zero digest is the absent identity: a table admitted under it would
// decide, and be recorded, as a policy that names no bytes. The same table
// under a bound identity is admitted.
#[test]
fn a_compatibility_policy_without_an_identity_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityPolicy, PayloadError, VersionRule,
    };

    let rules = || {
        vec![VersionRule {
            family: ArtifactFamily::Evidence,
            version: 1,
            readable: true,
            writable: true,
            migrate_to: vec![],
        }]
    };
    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(0), rules()),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        CompatibilityPolicy::admit_compatibility_policy(identity(30), rules())
            .map(|policy| policy.identity()),
        Ok(identity(30))
    );
    Ok(())
}

// A migration writes a new value at the target version, so a target version
// that may not be written refuses the migration decision and its plan. Reads
// and migrations are separate decisions: a mapped source that may not be read
// still migrates. The source need not be writable nor the target readable, and
// a migration the source does not map keeps that reason.
#[test]
fn migration_needs_a_writable_target() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        plan_payload_migration, ArtifactFamily, CompatibilityDecision, CompatibilityOperation,
        CompatibilityPolicy, CompatibilityRejection, CompatibilityRequest, MigrationRequest,
        PayloadError, VersionRule,
    };

    // Evidence v1, the source payload's version and never writable here, maps
    // to v2.
    let policy = |source_readable, target_readable, target_writable| {
        CompatibilityPolicy::admit_compatibility_policy(
            identity(30),
            vec![
                VersionRule {
                    family: ArtifactFamily::Evidence,
                    version: 1,
                    readable: source_readable,
                    writable: false,
                    migrate_to: vec![2],
                },
                VersionRule {
                    family: ArtifactFamily::Evidence,
                    version: 2,
                    readable: target_readable,
                    writable: target_writable,
                    migrate_to: vec![],
                },
            ],
        )
    };
    let migrate = CompatibilityRequest {
        family: ArtifactFamily::Evidence,
        operation: CompatibilityOperation::Migrate,
        source_version: 1,
        target_version: Some(2),
    };
    let source = source_payload()?;
    let plan = |policy: &CompatibilityPolicy| {
        plan_payload_migration(MigrationRequest {
            policy,
            source: &source,
            target_version: 2,
            predecessor_content_identity: identity(31),
            new_content_identity: identity(32),
            mapping_identity: Some(identity(33)),
            rollback_target: identity(31),
        })
    };

    let enabled = policy(true, true, true)?;
    assert_eq!(
        enabled.decide_compatibility(migrate),
        CompatibilityDecision::Migrate
    );
    assert_eq!(plan(&enabled).map(|plan| plan.target_version()), Ok(2));

    let unwritable_target = policy(true, true, false)?;
    assert_eq!(
        unwritable_target.decide_compatibility(migrate),
        CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
    );
    assert_eq!(
        plan(&unwritable_target),
        Err(PayloadError::CompatibilityRejected)
    );

    let unreadable_source = policy(false, true, true)?;
    assert_eq!(
        unreadable_source.decide_compatibility(migrate),
        CompatibilityDecision::Migrate
    );
    assert_eq!(
        plan(&unreadable_source).map(|plan| plan.target_version()),
        Ok(2)
    );

    let unreadable_target = policy(true, false, true)?;
    assert_eq!(
        unreadable_target.decide_compatibility(migrate),
        CompatibilityDecision::Migrate
    );

    assert_eq!(
        unwritable_target.decide_compatibility(CompatibilityRequest {
            source_version: 2,
            target_version: Some(1),
            ..migrate
        }),
        CompatibilityDecision::Reject(CompatibilityRejection::MigrationNotMapped)
    );
    Ok(())
}

// Payload versions start at 1, so version 0 names no schema generation: a rule
// for it, or a migration target of 0, is refused as an unknown version of the
// rule's family, on any rule. The first such rule in canonical family/version
// order is reported whatever the input order, and the same tables with a
// non-zero version or target are admitted.
#[test]
fn version_zero_is_refused_in_compatibility_rules() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityPolicy, PayloadError, VersionRule,
    };

    let rule = |family, version, migrate_to: Vec<u16>| VersionRule {
        family,
        version,
        readable: true,
        writable: true,
        migrate_to,
    };
    let admit = |rules| CompatibilityPolicy::admit_compatibility_policy(identity(30), rules);
    let unknown = |family| Err(PayloadError::UnknownVersion { family, version: 0 });

    // An episode rule for version 0 sorts after an evidence rule.
    let episode = |version| {
        vec![
            rule(ArtifactFamily::Evidence, 1, vec![]),
            rule(ArtifactFamily::Episode, version, vec![]),
        ]
    };
    assert_eq!(admit(episode(0)), unknown(ArtifactFamily::Episode));
    assert_eq!(admit(episode(1)).map(|policy| policy.rules().len()), Ok(2));

    // The second of four evidence rules lists 0 as its second target.
    let chain = |target| {
        vec![
            rule(ArtifactFamily::Evidence, 1, vec![2]),
            rule(ArtifactFamily::Evidence, 2, vec![3, target]),
            rule(ArtifactFamily::Evidence, 3, vec![]),
            rule(ArtifactFamily::Evidence, 4, vec![]),
        ]
    };
    assert_eq!(admit(chain(0)), unknown(ArtifactFamily::Evidence));
    assert_eq!(admit(chain(4)).map(|policy| policy.rules().len()), Ok(4));

    let evidence = rule(ArtifactFamily::Evidence, 0, vec![]);
    let episode = rule(ArtifactFamily::Episode, 0, vec![]);
    for rules in [
        vec![evidence.clone(), episode.clone()],
        vec![episode, evidence],
    ] {
        assert_eq!(admit(rules), unknown(ArtifactFamily::Evidence));
    }
    Ok(())
}

// A rule's migration targets are a set: admission keeps them sorted, so tables
// listing the same targets in another order are the same policy, and a target
// listed twice, adjacent or not, on any rule, is refused. The table with
// distinct targets is admitted.
#[test]
fn migration_targets_are_sorted_and_unique() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, CompatibilityPolicy, PayloadError, VersionRule,
    };

    let rule = |version, migrate_to: Vec<u16>| VersionRule {
        family: ArtifactFamily::Evidence,
        version,
        readable: true,
        writable: true,
        migrate_to,
    };
    // The second of four rules carries the targets.
    let table = |targets| {
        CompatibilityPolicy::admit_compatibility_policy(
            identity(30),
            vec![
                rule(1, vec![]),
                rule(2, targets),
                rule(3, vec![]),
                rule(4, vec![]),
            ],
        )
    };

    let sorted = table(vec![3, 4])?;
    assert_eq!(
        sorted.rules().get(1).map(|rule| rule.migrate_to.clone()),
        Some(vec![3, 4])
    );
    assert_eq!(table(vec![4, 3])?, sorted);

    let repeated = Err(PayloadError::InvalidCollection {
        field: "compatibility.duplicate_target",
    });
    assert_eq!(table(vec![3, 3]), repeated);
    assert_eq!(table(vec![3, 4, 3]), repeated);
    Ok(())
}
