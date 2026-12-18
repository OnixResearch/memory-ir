fn valid_artifact() -> Result<
    neural_stream_memory_ir_contracts_core::MemoryArtifact<&'static str>,
    neural_stream_memory_ir_contracts_core::DomainError,
> {
    Ok(neural_stream_memory_ir_contracts_core::MemoryArtifact {
        schema_version: neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION,
        id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("claim:database-port")?,
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
        payload: "database-main listens on 5433",
        modality: neural_stream_memory_ir_contracts_core::EpistemicModality::Asserted,
        authority: neural_stream_memory_ir_contracts_core::Authority {
            owner: String::from("principal:user"),
            scope: String::from("deployment:database-main"),
        },
        confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
            910_000,
        )?,
        salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(800_000)?,
        time: neural_stream_memory_ir_contracts_core::BitemporalFacts {
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(100),
                until: None,
            },
            recorded_at: 110,
        },
        relationships: neural_stream_memory_ir_contracts_core::Relationships {
            derived_from: vec![neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                "evidence:event-9182",
            )?],
            supports: Vec::new(),
            contradicts: Vec::new(),
            supersedes: vec![neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                "claim:database-port:v1",
            )?],
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        compiler_version: String::from("memory-compiler/1"),
        policy_version: String::from("memory-policy/1"),
        content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            [7; 32],
        ),
    })
}

#[test]
fn valid_typed_artifact_passes() -> Result<(), neural_stream_memory_ir_contracts_core::DomainError>
{
    assert_eq!(valid_artifact()?.validate(), Ok(()));
    Ok(())
}

#[test]
fn authority_confidence_and_salience_are_distinct(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let artifact = valid_artifact()?;
    assert_eq!(artifact.authority.owner, "principal:user");
    assert_eq!(artifact.confidence.confidence_ppm(), 910_000);
    assert_eq!(artifact.salience.salience_ppm(), 800_000);
    assert_eq!(
        neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
            neural_stream_memory_ir_contracts_core::SCORE_SCALE,
        )?
        .confidence_ppm(),
        neural_stream_memory_ir_contracts_core::SCORE_SCALE
    );
    let too_high = neural_stream_memory_ir_contracts_core::SCORE_SCALE.saturating_add(1);
    assert_eq!(
        neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(too_high),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::ScoreOutOfRange {
                value: too_high
            }
        )
    );
    Ok(())
}

#[test]
fn backward_valid_time_fails() -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut artifact = valid_artifact()?;
    artifact.time.valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(200),
        until: Some(199),
    };
    assert_eq!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::InvalidValidTime {
                from: 200,
                until: 199,
            }
        )
    );
    // An interval that ends where it starts does not run backward.
    artifact.time.valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(200),
        until: Some(200),
    };
    assert_eq!(artifact.validate(), Ok(()));
    Ok(())
}

#[test]
fn duplicate_and_self_relations_fail(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut artifact = valid_artifact()?;
    let evidence =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("evidence:event-9182")?;
    artifact.relationships.derived_from.push(evidence.clone());
    assert_eq!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::DuplicateRelation {
                relation: "derived_from",
                artifact_id: evidence,
            }
        )
    );

    let mut artifact = valid_artifact()?;
    artifact.relationships.supports.push(artifact.id.clone());
    assert_eq!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::SelfReference {
                relation: "supports",
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    "claim:database-port",
                )?,
            }
        )
    );
    Ok(())
}

// Contradiction relations reject self-reference just like every other relation.
#[test]
fn contradicts_rejects_self_reference(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut artifact = valid_artifact()?;
    artifact.relationships.contradicts.push(artifact.id.clone());
    assert_eq!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::SelfReference {
                relation: "contradicts",
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    "claim:database-port",
                )?,
            }
        )
    );
    Ok(())
}

#[test]
fn schema_and_required_text_fail_closed(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut artifact = valid_artifact()?;
    artifact.schema_version =
        neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION.saturating_add(1);
    assert_eq!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::UnsupportedSchema {
                expected: neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION,
                observed: neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION
                    .saturating_add(1),
            }
        )
    );

    let mut artifact = valid_artifact()?;
    artifact.compiler_version.clear();
    assert_eq!(
        artifact.validate(),
        Err(neural_stream_memory_ir_contracts_core::DomainError::EmptyField("compiler_version",))
    );

    let mut artifact = valid_artifact()?;
    artifact.policy_version.clear();
    assert_eq!(
        artifact.validate(),
        Err(neural_stream_memory_ir_contracts_core::DomainError::EmptyField("policy_version",))
    );
    Ok(())
}

#[test]
fn unbound_content_identity_fails_closed(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut artifact = valid_artifact()?;
    artifact.content_identity =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        artifact.validate(),
        Err(neural_stream_memory_ir_contracts_core::DomainError::MissingContentIdentity)
    );
    Ok(())
}

// The artifact identity is non-empty text; the absent identity is refused.
#[test]
fn an_empty_artifact_identity_is_refused() {
    assert_eq!(
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("").err(),
        Some(neural_stream_memory_ir_contracts_core::DomainError::EmptyField("artifact_id"))
    );
    assert!(neural_stream_memory_ir_contracts_core::ArtifactId::parse("claim:ok").is_ok());
}

// An extension artifact kind must name its external contract.
#[test]
fn an_empty_extension_kind_is_refused(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    let mut named = valid_artifact()?;
    named.kind = neural_stream_memory_ir_contracts_core::ArtifactKind::Other(String::from(
        "vendor:custom-kind",
    ));
    assert_eq!(named.validate(), Ok(()));

    let mut unnamed = valid_artifact()?;
    unnamed.kind = neural_stream_memory_ir_contracts_core::ArtifactKind::Other(String::new());
    assert_eq!(
        unnamed.validate().err(),
        Some(neural_stream_memory_ir_contracts_core::DomainError::EmptyField("artifact_kind"))
    );
    Ok(())
}

// Authority owner and scope are each required text, and each relation list
// rejects its own duplicates and self references.
#[test]
fn empty_authority_text_and_relation_duplicates_are_refused(
) -> Result<(), neural_stream_memory_ir_contracts_core::DomainError> {
    use neural_stream_memory_ir_contracts_core::DomainError;

    let artifact = valid_artifact()?;
    let mut ownerless = artifact.clone();
    ownerless.authority.owner = String::new();
    assert_eq!(
        ownerless.validate(),
        Err(DomainError::EmptyField("authority.owner"))
    );

    let mut scopeless = artifact.clone();
    scopeless.authority.scope = String::new();
    assert_eq!(
        scopeless.validate(),
        Err(DomainError::EmptyField("authority.scope"))
    );

    let self_reference = neural_stream_memory_ir_contracts_core::ArtifactId::parse("owner-self")?;
    let mut reflexive = valid_artifact()?;
    reflexive.id = self_reference.clone();
    reflexive.relationships.supports = vec![self_reference.clone()];
    assert_eq!(
        reflexive.validate(),
        Err(DomainError::SelfReference {
            relation: "supports",
            artifact_id: self_reference,
        })
    );

    let mut duplicated = valid_artifact()?;
    let repeated = neural_stream_memory_ir_contracts_core::ArtifactId::parse("repeated")?;
    duplicated.relationships.supersedes = vec![repeated.clone(), repeated.clone()];
    assert_eq!(
        duplicated.validate(),
        Err(DomainError::DuplicateRelation {
            relation: "supersedes",
            artifact_id: repeated,
        })
    );
    Ok(())
}
