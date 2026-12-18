type TestResult = Result<(), neural_stream_memory_ir_contracts_core::contracts::PayloadError>;

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn text(
    value: &str,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::DomainText,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
}

fn reference(
    role: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    byte: u8,
) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
        role,
        family,
        identity(byte),
    )
}

fn draft(
    inputs: Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    references: Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactReference>,
    evidence_kind: Option<neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind>,
    attachment_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    Ok(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: text("payload-content")?,
            inputs,
            references,
            evidence_kind,
            attachment_identity,
        },
    )
}

fn evidence_reference(
    byte: u8,
) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        byte,
    )
}

fn policy_reference(
    byte: u8,
) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
        byte,
    )
}

#[test]
fn evidence_claim_episode_and_rule_families_validate() -> TestResult {
    let evidence = neural_stream_memory_ir_contracts_core::contracts::admit_evidence(draft(
        vec![],
        vec![],
        Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation),
        None,
    )?)?;
    let episode = neural_stream_memory_ir_contracts_core::contracts::admit_episode(draft(
        vec![],
        vec![evidence_reference(1)],
        None,
        None,
    )?)?;
    let candidate = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        draft(vec![], vec![evidence_reference(2)], None, None)?,
    )?;
    let verified = neural_stream_memory_ir_contracts_core::contracts::admit_verified_claim(draft(
        vec![],
        vec![evidence_reference(3), policy_reference(4)],
        None,
        None,
    )?)?;
    let conflict = neural_stream_memory_ir_contracts_core::contracts::admit_conflict(draft(
        vec![],
        vec![
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
                5,
            ),
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
                6,
            ),
        ],
        None,
        None,
    )?)?;
    let hypothesis = neural_stream_memory_ir_contracts_core::contracts::admit_hypothesis(draft(
        vec![],
        vec![evidence_reference(7)],
        None,
        None,
    )?)?;
    let rule = neural_stream_memory_ir_contracts_core::contracts::admit_symbolic_rule(draft(
        vec![text("declared-input")?],
        vec![policy_reference(8)],
        None,
        None,
    )?)?;
    let families = [
        evidence, episode, candidate, verified, conflict, hypothesis, rule,
    ]
    .map(|payload| payload.family());
    assert_eq!(
        families[2],
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
    );
    assert_eq!(
        families[3],
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim
    );
    Ok(())
}

#[test]
fn skill_training_patch_image_and_activation_families_validate() -> TestResult {
    let skill = neural_stream_memory_ir_contracts_core::contracts::admit_typed_skill(draft(
        vec![],
        vec![reference(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
            10,
        )],
        None,
        None,
    )?)?;
    let request =
        neural_stream_memory_ir_contracts_core::contracts::admit_training_request(draft(
            vec![],
            vec![evidence_reference(11), policy_reference(12)],
            None,
            None,
        )?)?;
    let training_set =
        neural_stream_memory_ir_contracts_core::contracts::admit_training_set(draft(
            vec![],
            vec![reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                13,
            )],
            None,
            None,
        )?)?;
    let [patch, image, activation] = linked_derivatives()?;
    let families =
        [skill, request, training_set, patch, image, activation].map(|payload| payload.family());
    assert!(families
        .contains(&neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill));
    assert!(families
        .contains(&neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation));
    Ok(())
}

fn linked_derivatives() -> Result<
    [neural_stream_memory_ir_contracts_core::contracts::MemoryPayload; 3],
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let compiler = reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill,
        14,
    );
    let patch = neural_stream_memory_ir_contracts_core::contracts::admit_parametric_patch(draft(
        vec![],
        vec![compiler.clone()],
        None,
        Some(identity(15)),
    )?)?;
    assert_eq!(patch.attachment_identity(), Some(identity(15)));
    let image = neural_stream_memory_ir_contracts_core::contracts::admit_task_image(draft(
        vec![],
        vec![compiler, policy_reference(16), evidence_reference(17)],
        None,
        None,
    )?)?;
    let activation = neural_stream_memory_ir_contracts_core::contracts::admit_activation(draft(
        vec![],
        vec![
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage,
                18,
            ),
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch,
                19,
            ),
        ],
        None,
        None,
    )?)?;
    assert_eq!(
        activation
            .references()
            .iter()
            .find(|reference| {
                reference.expected_family()
                    == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch
            })
            .map(neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::content_identity),
        Some(identity(19))
    );
    Ok([patch, image, activation])
}

#[test]
fn family_reference_and_required_field_controls_fail_closed() -> TestResult {
    let candidate = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        draft(vec![], vec![evidence_reference(20)], None, None)?,
    )?;
    assert!(matches!(
        neural_stream_memory_ir_contracts_core::contracts::require_payload_family(
            &candidate,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
        ),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::PayloadFamilyMismatch { .. })
    ));
    assert_eq!(
        neural_stream_memory_ir_contracts_core::contracts::require_payload_family(
            &candidate,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
        ),
        Ok(())
    );
    let episode_test = reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        21,
    );
    assert!(
        neural_stream_memory_ir_contracts_core::contracts::admit_typed_skill(draft(
            vec![],
            vec![episode_test.clone()],
            None,
            None,
        )?)
        .is_err()
    );
    assert!(
        neural_stream_memory_ir_contracts_core::contracts::admit_symbolic_rule(draft(
            vec![],
            vec![policy_reference(22)],
            None,
            None,
        )?)
        .is_err()
    );
    assert!(
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("rule.input", "")
            .is_err()
    );
    assert!(matches!(
        neural_stream_memory_ir_contracts_core::contracts::validate_reference_resolution(
            &episode_test,
            neural_stream_memory_ir_contracts_core::contracts::ReferenceObservation {
                observed_family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                observed_identity: identity(21),
            },
        ),
        Err(neural_stream_memory_ir_contracts_core::contracts::PayloadError::ReferenceFamilyMismatch { .. })
    ));
    Ok(())
}

// The declared payload collection bound is inclusive and rejects one more.
#[test]
fn payload_collection_bounds_are_inclusive_and_exclusive_by_one() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{admit_evidence, PayloadError};

    let inputs = |count: usize| -> Result<Vec<_>, PayloadError> {
        (0..count)
            .map(|index| text(&format!("input-{index}")))
            .collect()
    };
    let references = |count: usize| -> Vec<_> {
        (0..count)
            .map(|index| evidence_reference(index as u8 + 1))
            .collect()
    };

    let at_maximum = draft(
        inputs(64)?,
        references(64),
        Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation),
        None,
    )?;
    admit_evidence(at_maximum)?;

    let too_many_inputs = draft(
        inputs(65)?,
        references(1),
        Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation),
        None,
    )?;
    assert_eq!(
        admit_evidence(too_many_inputs),
        Err(PayloadError::InvalidCollection {
            field: "payload.inputs"
        })
    );

    let too_many_references = draft(
        inputs(1)?,
        references(65),
        Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation),
        None,
    )?;
    assert_eq!(
        admit_evidence(too_many_references),
        Err(PayloadError::InvalidCollection {
            field: "payload.references"
        })
    );
    Ok(())
}

// A conflict record is exactly two claims: one claim conflicts with nothing, and
// three claims are a three-way conflict this family does not express.
#[test]
fn conflict_requires_exactly_two_claim_references() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_conflict, ArtifactFamily, ReferenceRole,
    };

    let claim = |byte: u8, family: ArtifactFamily| reference(ReferenceRole::Evidence, family, byte);
    assert!(admit_conflict(draft(
        vec![],
        vec![claim(30, ArtifactFamily::CandidateClaim)],
        None,
        None,
    )?)
    .is_err());
    assert!(admit_conflict(draft(
        vec![],
        vec![
            claim(31, ArtifactFamily::CandidateClaim),
            claim(32, ArtifactFamily::VerifiedClaim),
            claim(33, ArtifactFamily::CandidateClaim),
        ],
        None,
        None,
    )?)
    .is_err());
    let conflict = admit_conflict(draft(
        vec![],
        vec![
            claim(34, ArtifactFamily::CandidateClaim),
            claim(35, ArtifactFamily::CandidateClaim),
        ],
        None,
        None,
    )?)?;
    assert_eq!(conflict.family(), ArtifactFamily::Conflict);
    Ok(())
}

// A required reference must carry the family the record's meaning depends on:
// a verified claim's policy must be a symbolic rule, and an activation must bind
// a task image to a parametric patch.
#[test]
fn required_reference_families_are_enforced() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_activation, admit_verified_claim, ArtifactFamily, ReferenceRole,
    };

    assert!(admit_verified_claim(draft(
        vec![],
        vec![
            evidence_reference(40),
            reference(ReferenceRole::Policy, ArtifactFamily::Evidence, 41),
        ],
        None,
        None,
    )?)
    .is_err());

    let patch = reference(ReferenceRole::Compiler, ArtifactFamily::ParametricPatch, 42);
    assert!(admit_activation(draft(
        vec![],
        vec![
            reference(ReferenceRole::Evidence, ArtifactFamily::Episode, 43),
            patch.clone(),
        ],
        None,
        None,
    )?)
    .is_err());
    let image = reference(ReferenceRole::Evidence, ArtifactFamily::TaskImage, 44);
    assert!(admit_activation(draft(
        vec![],
        vec![
            image.clone(),
            reference(ReferenceRole::Compiler, ArtifactFamily::Evidence, 45),
        ],
        None,
        None,
    )?)
    .is_err());
    let activation = admit_activation(draft(vec![], vec![image, patch], None, None)?)?;
    assert_eq!(activation.family(), ArtifactFamily::Activation);
    Ok(())
}

// A reference resolves only to its exact artifact identity, even when the
// observed family matches.
#[test]
fn reference_resolution_requires_the_exact_identity() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        validate_reference_resolution, ArtifactFamily, ArtifactReference, PayloadError,
        ReferenceObservation, ReferenceRole,
    };

    let reference = ArtifactReference::bind(
        ReferenceRole::Evidence,
        ArtifactFamily::Evidence,
        identity(20),
    );
    assert_eq!(
        validate_reference_resolution(
            &reference,
            ReferenceObservation {
                observed_family: ArtifactFamily::Evidence,
                observed_identity: identity(20),
            },
        ),
        Ok(())
    );
    assert_eq!(
        validate_reference_resolution(
            &reference,
            ReferenceObservation {
                observed_family: ArtifactFamily::Evidence,
                observed_identity: identity(21),
            },
        ),
        Err(PayloadError::ReferenceIdentityMismatch)
    );
    Ok(())
}

// A zero schema version is unknown, and each collection rejects its own
// duplicate value independently.
#[test]
fn zero_version_and_duplicate_collections_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_evidence, ArtifactFamily, EvidenceRecordKind, PayloadError,
    };

    let single_input = || -> Result<Vec<_>, PayloadError> { Ok(vec![text("single-input")?]) };
    let single_reference = || vec![evidence_reference(19)];

    let mut unversioned = draft(
        single_input()?,
        single_reference(),
        Some(EvidenceRecordKind::Observation),
        None,
    )?;
    unversioned.schema_version = 0;
    assert_eq!(
        admit_evidence(unversioned),
        Err(PayloadError::UnknownVersion {
            family: ArtifactFamily::Evidence,
            version: 0,
        })
    );

    let duplicate_text = text("repeated-input")?;
    let duplicate_inputs = draft(
        vec![duplicate_text.clone(), duplicate_text],
        single_reference(),
        Some(EvidenceRecordKind::Observation),
        None,
    )?;
    assert_eq!(
        admit_evidence(duplicate_inputs),
        Err(PayloadError::InvalidCollection {
            field: "payload.duplicate_value"
        })
    );

    let repeated_reference = evidence_reference(20);
    let duplicate_references = draft(
        single_input()?,
        vec![repeated_reference.clone(), repeated_reference],
        Some(EvidenceRecordKind::Observation),
        None,
    )?;
    assert_eq!(
        admit_evidence(duplicate_references),
        Err(PayloadError::InvalidCollection {
            field: "payload.duplicate_value"
        })
    );
    Ok(())
}

// Domain text is bounded inclusively at 4096 bytes.
#[test]
fn domain_text_is_bounded_inclusively_at_the_declared_maximum() {
    use neural_stream_memory_ir_contracts_core::contracts::{DomainText, PayloadError};

    let at_maximum = "x".repeat(4_096);
    assert_eq!(
        DomainText::parse("fixture", at_maximum)
            .map(|text| text.as_str().len())
            .map_err(|_error| "maximum text must parse"),
        Ok(4_096)
    );
    let over = "x".repeat(4_097);
    assert_eq!(
        DomainText::parse("fixture", over),
        Err(PayloadError::InvalidText { field: "fixture" })
    );
}

// A parametric patch must name the manifest it applies; the draft's attachment
// identity is the only carrier for it.
// A parametric patch must name the manifest it applies; the draft's attachment
// identity is the only carrier for it.
#[test]
fn parametric_patch_requires_an_attachment_identity() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_parametric_patch, ArtifactFamily, PayloadError, ReferenceRole,
    };

    let compiler = reference(ReferenceRole::Compiler, ArtifactFamily::TypedSkill, 41);
    assert_eq!(
        admit_parametric_patch(draft(vec![], vec![compiler.clone()], None, None)?),
        Err(PayloadError::InvalidCollection {
            field: "parametric_patch.manifest_identity"
        })
    );

    let attached =
        admit_parametric_patch(draft(vec![], vec![compiler], None, Some(identity(42)))?)?;
    assert_eq!(attached.attachment_identity(), Some(identity(42)));
    Ok(())
}

// A required reference role and an evidence record kind are each enforced on their
// own, not inferred from the references that happen to be present.
#[test]
fn missing_reference_roles_and_evidence_kind_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_evidence, admit_task_image, ArtifactFamily, EvidenceRecordKind, PayloadError,
        ReferenceRole,
    };

    let compiler = reference(ReferenceRole::Compiler, ArtifactFamily::TaskImage, 60);
    let policy = policy_reference(61);
    let evidence = evidence_reference(62);
    assert!(admit_task_image(draft(
        vec![],
        vec![compiler.clone(), policy.clone(), evidence.clone()],
        None,
        None,
    )?)
    .is_ok());

    assert_eq!(
        admit_task_image(draft(
            vec![],
            vec![compiler.clone(), evidence.clone()],
            None,
            None,
        )?),
        Err(PayloadError::ReferenceRoleMismatch {
            expected: ReferenceRole::Policy,
            observed: ReferenceRole::Compiler,
        })
    );

    assert_eq!(
        admit_task_image(draft(vec![], vec![compiler.clone(), policy], None, None)?),
        Err(PayloadError::ReferenceRoleMismatch {
            expected: ReferenceRole::Evidence,
            observed: ReferenceRole::Compiler,
        })
    );

    assert_eq!(
        admit_evidence(draft(vec![], vec![evidence], None, None)?),
        Err(PayloadError::InvalidCollection {
            field: "evidence.record_kind"
        })
    );
    assert!(admit_evidence(draft(
        vec![],
        vec![evidence_reference(63)],
        Some(EvidenceRecordKind::Observation),
        None,
    )?)
    .is_ok());
    Ok(())
}

// Admitted payload inputs and references are canonical regardless of draft order.
#[test]
fn payload_inputs_and_references_are_sorted_before_return() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_evidence, ArtifactFamily, ArtifactReference, EvidenceRecordKind, ReferenceRole,
    };

    let references = vec![
        ArtifactReference::bind(
            ReferenceRole::Evidence,
            ArtifactFamily::Evidence,
            identity(2),
        ),
        ArtifactReference::bind(
            ReferenceRole::Evidence,
            ArtifactFamily::Evidence,
            identity(1),
        ),
    ];
    let payload = admit_evidence(draft(
        vec![text("z-input")?, text("a-input")?],
        references,
        Some(EvidenceRecordKind::Observation),
        None,
    )?)?;

    assert_eq!(payload.inputs(), [text("a-input")?, text("z-input")?]);
    assert_eq!(
        payload.references(),
        [
            ArtifactReference::bind(
                ReferenceRole::Evidence,
                ArtifactFamily::Evidence,
                identity(1),
            ),
            ArtifactReference::bind(
                ReferenceRole::Evidence,
                ArtifactFamily::Evidence,
                identity(2),
            ),
        ]
    );
    Ok(())
}

// A verified claim requires an evidence-role reference independently of policy.
#[test]
fn verified_claim_requires_evidence_reference() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_verified_claim, ArtifactFamily, PayloadError, ReferenceRole,
    };
    let policy = reference(ReferenceRole::Policy, ArtifactFamily::SymbolicRule, 80);
    assert_eq!(
        admit_verified_claim(draft(vec![], vec![policy], None, None)?),
        Err(PayloadError::ReferenceRoleMismatch {
            expected: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
            observed: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        })
    );
    Ok(())
}

// A training request requires evidence even when its policy link is present.
#[test]
fn training_request_requires_evidence_reference() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{admit_training_request, PayloadError};
    assert_eq!(
        admit_training_request(draft(vec![], vec![policy_reference(81)], None, None)?),
        Err(PayloadError::ReferenceRoleMismatch {
            expected: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
            observed: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        })
    );
    Ok(())
}

// A task image requires a compiler link even when its policy and evidence links exist.
#[test]
fn task_image_requires_compiler_reference() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{admit_task_image, PayloadError};
    assert_eq!(
        admit_task_image(draft(
            vec![],
            vec![policy_reference(82), evidence_reference(83)],
            None,
            None,
        )?),
        Err(PayloadError::ReferenceRoleMismatch {
            expected: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
            observed: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        })
    );
    Ok(())
}

// Missing required roles on an empty collection return the field-specific closed error.
#[test]
fn empty_required_reference_collection_is_rejected() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{admit_training_request, PayloadError};
    assert_eq!(
        admit_training_request(draft(vec![], vec![], None, None)?),
        Err(PayloadError::InvalidCollection {
            field: "references.evidence"
        })
    );
    Ok(())
}

// The closed error names the reference role the family required, so a caller
// learns which reference collection is missing, not merely that one is.
#[test]
fn missing_reference_collection_names_the_required_role() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_symbolic_rule, admit_task_image, ArtifactFamily, PayloadError, ReferenceRole,
    };

    assert_eq!(
        admit_task_image(draft(vec![], vec![], None, None)?),
        Err(PayloadError::InvalidCollection {
            field: "references.compiler"
        })
    );

    let policy = reference(ReferenceRole::Policy, ArtifactFamily::SymbolicRule, 83);
    assert_eq!(
        admit_symbolic_rule(draft(vec![text("rule-input")?], vec![], None, None)?),
        Err(PayloadError::InvalidCollection {
            field: "references.policy"
        })
    );
    assert!(
        admit_symbolic_rule(draft(vec![text("rule-input")?], vec![policy], None, None)?).is_ok()
    );
    Ok(())
}

type Admit = fn(
    neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
>;

// One admissible draft per family, with the function that admits it. Each draft
// binds every reference its family requires; the evidence record also carries
// an optional evidence reference, and the latent encoding encodes sources of
// two families.
fn family_drafts() -> Result<
    Vec<(
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
        Admit,
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
    )>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_activation, admit_candidate_claim, admit_conflict, admit_episode, admit_evidence,
        admit_hypothesis, admit_latent_encoding, admit_parametric_patch, admit_symbolic_rule,
        admit_task_image, admit_training_request, admit_training_set, admit_typed_skill,
        admit_verified_claim, ArtifactFamily, EvidenceRecordKind, ReferenceRole,
    };

    let compiler = reference(ReferenceRole::Compiler, ArtifactFamily::TypedSkill, 14);
    Ok(vec![
        (
            ArtifactFamily::Evidence,
            admit_evidence as Admit,
            draft(
                vec![],
                vec![evidence_reference(1)],
                Some(EvidenceRecordKind::Observation),
                None,
            )?,
        ),
        (
            ArtifactFamily::Episode,
            admit_episode,
            draft(vec![], vec![evidence_reference(1)], None, None)?,
        ),
        (
            ArtifactFamily::CandidateClaim,
            admit_candidate_claim,
            draft(vec![], vec![evidence_reference(2)], None, None)?,
        ),
        (
            ArtifactFamily::VerifiedClaim,
            admit_verified_claim,
            draft(
                vec![],
                vec![evidence_reference(3), policy_reference(4)],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::Conflict,
            admit_conflict,
            draft(
                vec![],
                vec![
                    reference(ReferenceRole::Evidence, ArtifactFamily::CandidateClaim, 5),
                    reference(ReferenceRole::Evidence, ArtifactFamily::VerifiedClaim, 6),
                ],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::Hypothesis,
            admit_hypothesis,
            draft(vec![], vec![evidence_reference(7)], None, None)?,
        ),
        (
            ArtifactFamily::SymbolicRule,
            admit_symbolic_rule,
            draft(
                vec![text("declared-input")?],
                vec![policy_reference(8)],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::TypedSkill,
            admit_typed_skill,
            draft(
                vec![],
                vec![reference(ReferenceRole::Test, ArtifactFamily::Evidence, 10)],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::TrainingRequest,
            admit_training_request,
            draft(
                vec![],
                vec![evidence_reference(11), policy_reference(12)],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::TrainingSet,
            admit_training_set,
            draft(
                vec![],
                vec![reference(
                    ReferenceRole::Evidence,
                    ArtifactFamily::Episode,
                    13,
                )],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::ParametricPatch,
            admit_parametric_patch,
            draft(vec![], vec![compiler.clone()], None, Some(identity(15)))?,
        ),
        (
            ArtifactFamily::TaskImage,
            admit_task_image,
            draft(
                vec![],
                vec![compiler, policy_reference(16), evidence_reference(17)],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::Activation,
            admit_activation,
            draft(
                vec![],
                vec![
                    reference(ReferenceRole::Evidence, ArtifactFamily::TaskImage, 18),
                    reference(ReferenceRole::Compiler, ArtifactFamily::ParametricPatch, 19),
                ],
                None,
                None,
            )?,
        ),
        (
            ArtifactFamily::LatentEncoding,
            admit_latent_encoding,
            draft(
                vec![],
                vec![
                    evidence_reference(20),
                    reference(ReferenceRole::Evidence, ArtifactFamily::Episode, 21),
                ],
                None,
                Some(identity(22)),
            )?,
        ),
    ])
}

// Every reference binds content: the all-zero digest is the absent identity and
// is refused in each role of each family, whether the family requires the
// reference or not, while the same draft with its bound identity is admitted.
// Only the all-zero digest is absent: a single non-zero byte binds content.
// r[verify memory_payloads.families]
#[test]
fn an_absent_reference_identity_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_episode, ArtifactFamily, ArtifactReference, PayloadError, ReferenceRole,
    };

    for (family, admit, bound) in family_drafts()? {
        assert_eq!(
            admit(bound.clone()).map(|payload| payload.family()),
            Ok(family)
        );
        for index in 0..bound.references.len() {
            let mut absent = bound.clone();
            if let Some(reference) = absent.references.get_mut(index) {
                *reference = ArtifactReference::bind(
                    reference.role(),
                    reference.expected_family(),
                    identity(0),
                );
            }
            assert_eq!(
                admit(absent),
                Err(PayloadError::MissingIdentity),
                "{family:?} reference {index}"
            );
        }
    }

    let last_byte_only = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        std::array::from_fn(|index| u8::from(index == 31)),
    );
    let bound = ArtifactReference::bind(
        ReferenceRole::Evidence,
        ArtifactFamily::Evidence,
        last_byte_only,
    );
    assert_eq!(
        admit_episode(draft(vec![], vec![bound], None, None)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::Episode)
    );
    Ok(())
}

// An attachment binds content like a reference: a parametric patch or a latent
// encoding whose manifest identity is the all-zero digest names no manifest,
// and no other family may attach the absent identity either. The same drafts
// with a bound attachment are admitted.
// r[verify memory_payloads.invariants]
#[test]
fn an_absent_attachment_identity_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_evidence, admit_latent_encoding, admit_parametric_patch, ArtifactFamily,
        EvidenceRecordKind, PayloadError, ReferenceRole,
    };

    let compiler = reference(ReferenceRole::Compiler, ArtifactFamily::TypedSkill, 14);
    let patch = |attachment| draft(vec![], vec![compiler.clone()], None, Some(attachment));
    assert_eq!(
        admit_parametric_patch(patch(identity(0))?),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        admit_parametric_patch(patch(identity(15))?).map(|payload| payload.attachment_identity()),
        Ok(Some(identity(15)))
    );

    let latent = |attachment| draft(vec![], vec![evidence_reference(20)], None, Some(attachment));
    assert_eq!(
        admit_latent_encoding(latent(identity(0))?),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        admit_latent_encoding(latent(identity(22))?).map(|payload| payload.attachment_identity()),
        Ok(Some(identity(22)))
    );

    let evidence = |attachment| {
        draft(
            vec![],
            vec![],
            Some(EvidenceRecordKind::Observation),
            Some(attachment),
        )
    };
    assert_eq!(
        admit_evidence(evidence(identity(0))?),
        Err(PayloadError::MissingIdentity)
    );
    assert_eq!(
        admit_evidence(evidence(identity(21))?).map(|payload| payload.attachment_identity()),
        Ok(Some(identity(21)))
    );
    Ok(())
}

// A reference bound to the all-zero digest names no bytes, so it resolves to
// nothing: not to an observation of the same absent identity, and not to any
// other observation. The same reference bound to an identity resolves to it.
#[test]
fn an_absent_reference_identity_resolves_to_nothing() {
    use neural_stream_memory_ir_contracts_core::contracts::{
        validate_reference_resolution, ArtifactFamily, ArtifactReference, PayloadError,
        ReferenceObservation, ReferenceRole,
    };

    let resolve = |bound: u8, observed: u8| {
        validate_reference_resolution(
            &ArtifactReference::bind(
                ReferenceRole::Evidence,
                ArtifactFamily::Evidence,
                identity(bound),
            ),
            ReferenceObservation {
                observed_family: ArtifactFamily::Evidence,
                observed_identity: identity(observed),
            },
        )
    };
    assert_eq!(resolve(20, 20), Ok(()));
    assert_eq!(resolve(0, 0), Err(PayloadError::MissingIdentity));
    assert_eq!(resolve(0, 20), Err(PayloadError::MissingIdentity));
}

// One content identity decodes to one family, so a payload that binds it with
// two expected families holds a reference that can never resolve. That is
// refused within one role and across roles, wherever the two references sort,
// and the same drafts with distinct identities are admitted.
#[test]
fn one_identity_bound_to_two_families_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_activation, admit_conflict, admit_episode, admit_task_image, admit_verified_claim,
        ArtifactFamily, PayloadError, ReferenceRole,
    };

    let refused = Err(PayloadError::InvalidCollection {
        field: "payload.identity_family",
    });

    // An episode cites 1 as evidence and as an episode in the evidence role.
    let episode = |other: u8| {
        draft(
            vec![],
            vec![
                evidence_reference(1),
                reference(ReferenceRole::Evidence, ArtifactFamily::Episode, other),
            ],
            None,
            None,
        )
    };
    assert_eq!(admit_episode(episode(1)?), refused);
    assert_eq!(
        admit_episode(episode(2)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::Episode)
    );

    // A verified claim's evidence is also its policy rule.
    let verified = |policy: u8| {
        draft(
            vec![],
            vec![evidence_reference(3), policy_reference(policy)],
            None,
            None,
        )
    };
    assert_eq!(admit_verified_claim(verified(3)?), refused);
    assert_eq!(
        admit_verified_claim(verified(4)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::VerifiedClaim)
    );

    // A task image's evidence is also its compiler, with its policy reference
    // sorting between the two, or also its policy, a pair that leaves out the
    // first reference in canonical order.
    let image = |evidence: u8| {
        draft(
            vec![],
            vec![
                reference(ReferenceRole::Compiler, ArtifactFamily::TypedSkill, 14),
                policy_reference(16),
                evidence_reference(evidence),
            ],
            None,
            None,
        )
    };
    assert_eq!(admit_task_image(image(14)?), refused);
    assert_eq!(admit_task_image(image(16)?), refused);
    assert_eq!(
        admit_task_image(image(17)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::TaskImage)
    );

    // An activation's task image is also its patch.
    let activation = |patch: u8| {
        draft(
            vec![],
            vec![
                reference(ReferenceRole::Evidence, ArtifactFamily::TaskImage, 18),
                reference(
                    ReferenceRole::Compiler,
                    ArtifactFamily::ParametricPatch,
                    patch,
                ),
            ],
            None,
            None,
        )
    };
    assert_eq!(admit_activation(activation(18)?), refused);
    assert_eq!(
        admit_activation(activation(19)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::Activation)
    );

    // A conflict names one claim as both a candidate and a verified claim.
    let conflict = |verified: u8| {
        draft(
            vec![],
            vec![
                reference(ReferenceRole::Evidence, ArtifactFamily::CandidateClaim, 5),
                reference(
                    ReferenceRole::Evidence,
                    ArtifactFamily::VerifiedClaim,
                    verified,
                ),
            ],
            None,
            None,
        )
    };
    assert_eq!(admit_conflict(conflict(5)?), refused);
    assert_eq!(
        admit_conflict(conflict(6)?).map(|payload| payload.family()),
        Ok(ArtifactFamily::Conflict)
    );
    Ok(())
}

// A conflict is a disagreement between two claims, so its two claim references
// name two distinct claims: one claim cited twice, under two roles, conflicts
// with nothing, for candidate and verified claims alike. The same drafts with
// two distinct claims are admitted.
#[test]
fn a_conflict_between_a_claim_and_itself_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_conflict, ArtifactFamily, PayloadError, ReferenceRole,
    };

    for family in [
        ArtifactFamily::CandidateClaim,
        ArtifactFamily::VerifiedClaim,
    ] {
        let conflict = |other: u8| {
            draft(
                vec![],
                vec![
                    reference(ReferenceRole::Evidence, family, 34),
                    reference(ReferenceRole::Policy, family, other),
                ],
                None,
                None,
            )
        };
        assert_eq!(
            admit_conflict(conflict(34)?),
            Err(PayloadError::InvalidCollection {
                field: "conflict.claims"
            }),
            "{family:?}"
        );
        assert_eq!(
            admit_conflict(conflict(35)?).map(|payload| payload.family()),
            Ok(ArtifactFamily::Conflict),
            "{family:?}"
        );
    }
    Ok(())
}

// Where a family requires a reference family for a role, every reference in
// that role carries it: a skill test that points to an episode is refused even
// beside an evidence test, and likewise a verified claim's policy, a training
// set's evidence and an activation's image and patch. The first reference that
// does not carry the family, in canonical order, is reported. The same drafts
// with the extra reference in the required family are admitted.
#[test]
fn every_reference_of_a_role_carries_its_required_family() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_activation, admit_training_set, admit_typed_skill, admit_verified_claim,
        ArtifactFamily, PayloadError, ReferenceRole,
    };

    let image = reference(ReferenceRole::Evidence, ArtifactFamily::TaskImage, 44);
    let patch = reference(ReferenceRole::Compiler, ArtifactFamily::ParametricPatch, 42);
    let cases = [
        (
            admit_typed_skill as Admit,
            vec![reference(ReferenceRole::Test, ArtifactFamily::Evidence, 10)],
            ReferenceRole::Test,
            21,
            ArtifactFamily::Evidence,
            ArtifactFamily::Episode,
        ),
        (
            admit_verified_claim,
            vec![evidence_reference(40), policy_reference(4)],
            ReferenceRole::Policy,
            41,
            ArtifactFamily::SymbolicRule,
            ArtifactFamily::Evidence,
        ),
        (
            admit_training_set,
            vec![reference(
                ReferenceRole::Evidence,
                ArtifactFamily::Episode,
                13,
            )],
            ReferenceRole::Evidence,
            1,
            ArtifactFamily::Episode,
            ArtifactFamily::Evidence,
        ),
        (
            admit_activation,
            vec![image.clone(), patch.clone()],
            ReferenceRole::Evidence,
            43,
            ArtifactFamily::TaskImage,
            ArtifactFamily::Episode,
        ),
        (
            admit_activation,
            vec![image, patch],
            ReferenceRole::Compiler,
            45,
            ArtifactFamily::ParametricPatch,
            ArtifactFamily::Evidence,
        ),
    ];
    for (admit, bound, role, byte, expected, observed) in cases {
        let with = |family| {
            let mut references = bound.clone();
            references.push(reference(role, family, byte));
            draft(vec![], references, None, None)
        };
        assert_eq!(
            admit(with(observed)?),
            Err(PayloadError::ReferenceFamilyMismatch { expected, observed }),
            "{role:?} {observed:?}"
        );
        let admitted = reference(role, expected, byte);
        assert_eq!(
            admit(with(expected)?).map(|payload| payload.references().contains(&admitted)),
            Ok(true),
            "{role:?} {expected:?}"
        );
    }
    Ok(())
}

// An evidence kind gives evidence semantics and is present only for evidence
// records: every other family refuses each kind, and the same drafts without a
// kind are admitted.
// r[verify memory_payloads.families]
#[test]
fn an_evidence_kind_outside_evidence_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, EvidenceRecordKind, PayloadError,
    };

    let kinds = [
        EvidenceRecordKind::Observation,
        EvidenceRecordKind::Assertion,
        EvidenceRecordKind::Execution,
    ];
    for (family, admit, bound) in family_drafts()? {
        if family == ArtifactFamily::Evidence {
            continue;
        }
        assert_eq!(
            admit(bound.clone()).map(|payload| payload.evidence_kind()),
            Ok(None),
            "{family:?}"
        );
        for kind in kinds {
            let mut kinded = bound.clone();
            kinded.evidence_kind = Some(kind);
            assert_eq!(
                admit(kinded),
                Err(PayloadError::InvalidCollection {
                    field: "evidence.record_kind"
                }),
                "{family:?} {kind:?}"
            );
        }
    }
    Ok(())
}

// A learned latent memory store has its own family: a complete latent encoding,
// with its store manifest attached and the sources it encodes bound as
// evidence, is admitted as a latent encoding, keeps its manifest and its
// sources in canonical order, and is no other family when one is requested.
// r[verify memory_payloads.families]
#[test]
fn a_complete_latent_encoding_is_admitted_as_its_own_family() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_latent_encoding, require_payload_family, ArtifactFamily, PayloadError, ReferenceRole,
    };

    let episode = reference(ReferenceRole::Evidence, ArtifactFamily::Episode, 21);
    let latent = admit_latent_encoding(draft(
        vec![],
        vec![episode.clone(), evidence_reference(20)],
        None,
        Some(identity(22)),
    )?)?;
    assert_eq!(latent.family(), ArtifactFamily::LatentEncoding);
    assert_eq!(latent.attachment_identity(), Some(identity(22)));
    assert_eq!(latent.references(), [evidence_reference(20), episode]);
    assert_eq!(
        require_payload_family(&latent, ArtifactFamily::LatentEncoding),
        Ok(())
    );
    assert_eq!(
        require_payload_family(&latent, ArtifactFamily::ParametricPatch),
        Err(PayloadError::PayloadFamilyMismatch {
            expected: ArtifactFamily::ParametricPatch,
            observed: ArtifactFamily::LatentEncoding,
        })
    );
    Ok(())
}

// A latent encoding names the store manifest it represents, and the draft's
// attachment identity is the only carrier for it. Without one it is refused,
// even when its references would satisfy an activation's contract: a latent
// encoding is never validated as another family. The same drafts with the
// manifest attached are admitted.
// r[verify memory_payloads.invariants]
#[test]
fn a_latent_encoding_requires_its_store_manifest() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_latent_encoding, ArtifactFamily, PayloadError, ReferenceRole,
    };

    let sources = vec![evidence_reference(20)];
    let activation_shaped = vec![
        reference(ReferenceRole::Evidence, ArtifactFamily::TaskImage, 18),
        reference(ReferenceRole::Compiler, ArtifactFamily::ParametricPatch, 19),
    ];
    for references in [sources, activation_shaped] {
        let encode = |manifest| draft(vec![], references.clone(), None, manifest);
        assert_eq!(
            admit_latent_encoding(encode(None)?),
            Err(PayloadError::InvalidCollection {
                field: "latent_encoding.manifest_identity"
            }),
            "{references:?}"
        );
        assert_eq!(
            admit_latent_encoding(encode(Some(identity(22)))?)
                .map(|payload| payload.attachment_identity()),
            Ok(Some(identity(22))),
            "{references:?}"
        );
    }
    Ok(())
}

// A latent encoding binds the admitted sources it encodes as evidence; a
// manifest alone is not enough. Without an evidence reference it is refused
// with the missing-role error, naming the first reference it binds in each
// other role, or the evidence field when it binds none. A store encodes
// persistent sources, so an evidence reference to an activation or to another
// latent encoding is refused, alone or beside an admitted source in either
// draft order; the same reference in another role is no source. A missing
// manifest is reported before either rule. One evidence reference to a source
// of each of the 12 other families is admitted.
// r[verify memory_payloads.invariants]
#[test]
fn a_latent_encoding_requires_an_encoded_evidence_source() -> TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::{
        admit_latent_encoding, ArtifactFamily, PayloadError, ReferenceRole,
    };

    let missing_manifest = Err(PayloadError::InvalidCollection {
        field: "latent_encoding.manifest_identity",
    });
    let encode = |references| draft(vec![], references, None, Some(identity(22)));
    assert_eq!(
        admit_latent_encoding(encode(vec![])?),
        Err(PayloadError::InvalidCollection {
            field: "references.evidence"
        })
    );
    assert_eq!(
        admit_latent_encoding(draft(vec![], vec![], None, None)?),
        missing_manifest
    );
    let other_roles = [
        ReferenceRole::Compiler,
        ReferenceRole::Policy,
        ReferenceRole::Predecessor,
        ReferenceRole::Test,
    ];
    for role in other_roles {
        assert_eq!(
            admit_latent_encoding(encode(vec![reference(role, ArtifactFamily::Evidence, 20)])?),
            Err(PayloadError::ReferenceRoleMismatch {
                expected: ReferenceRole::Evidence,
                observed: role,
            }),
            "{role:?}"
        );
    }

    let unencodable = [ArtifactFamily::Activation, ArtifactFamily::LatentEncoding];
    let refused = Err(PayloadError::InvalidCollection {
        field: "latent_encoding.source_family",
    });
    let admitted_source = evidence_reference(21);
    for family in unencodable {
        let source = reference(ReferenceRole::Evidence, family, 20);
        for references in [
            vec![source.clone()],
            vec![source.clone(), admitted_source.clone()],
            vec![admitted_source.clone(), source.clone()],
        ] {
            assert_eq!(
                admit_latent_encoding(encode(references.clone())?),
                refused,
                "{references:?}"
            );
        }
        assert_eq!(
            admit_latent_encoding(draft(vec![], vec![source], None, None)?),
            missing_manifest,
            "{family:?}"
        );
        for role in other_roles {
            let beside = vec![admitted_source.clone(), reference(role, family, 20)];
            assert_eq!(
                admit_latent_encoding(encode(beside)?).map(|payload| payload.family()),
                Ok(ArtifactFamily::LatentEncoding),
                "{family:?} {role:?}"
            );
        }
    }

    let mut encodable = 0;
    for (family, _, _) in family_drafts()? {
        if unencodable.contains(&family) {
            continue;
        }
        assert_eq!(
            admit_latent_encoding(encode(vec![reference(
                ReferenceRole::Evidence,
                family,
                20
            )])?)
            .map(|payload| payload.family()),
            Ok(ArtifactFamily::LatentEncoding),
            "{family:?}"
        );
        encodable += 1;
    }
    assert_eq!(encodable, 12);
    Ok(())
}
