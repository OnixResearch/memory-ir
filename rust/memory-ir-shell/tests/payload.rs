type TestResult = Result<(), neural_stream_memory_ir_shell::kamacite::error::Failure>;

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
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
    references: Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactReference>,
    inputs: Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    kind: Option<neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind>,
    attachment: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    Ok(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: 1,
            content: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "content", "value",
            )?,
            inputs,
            references,
            evidence_kind: kind,
            attachment_identity: attachment,
        },
    )
}

fn evidence(byte: u8) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        byte,
    )
}

fn policy(byte: u8) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
        byte,
    )
}

fn first_payloads() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    Ok(vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_evidence(draft(
            vec![],
            vec![],
            Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution),
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_episode(draft(
            vec![evidence(1)],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(draft(
            vec![evidence(2)],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_verified_claim(draft(
            vec![evidence(3), policy(4)],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_conflict(draft(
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
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_hypothesis(draft(
            vec![evidence(7)],
            vec![],
            None,
            None,
        )?)?,
    ])
}

fn second_payloads() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    Ok(vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_symbolic_rule(draft(
            vec![policy(8)],
            vec![
                neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("input", "x")?,
            ],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_typed_skill(draft(
            vec![reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                9,
            )],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_training_request(draft(
            vec![evidence(11), policy(12)],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_training_set(draft(
            vec![reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                13,
            )],
            vec![],
            None,
            None,
        )?)?,
    ])
}

fn materialized_payloads() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let compiler = reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill,
        10,
    );
    debug_assert_eq!(
        compiler.role(),
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler
    );
    debug_assert_eq!(
        compiler.expected_family(),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill
    );
    Ok(vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_parametric_patch(draft(
            vec![compiler.clone()],
            vec![],
            None,
            Some(identity(14)),
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_task_image(draft(
            vec![compiler, policy(15), evidence(16)],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_activation(draft(
            vec![
                reference(
                    neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage,
                    17,
                ),
                reference(
                    neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch,
                    18,
                ),
            ],
            vec![],
            None,
            None,
        )?)?,
        neural_stream_memory_ir_contracts_core::contracts::admit_latent_encoding(draft(
            vec![evidence(19)],
            vec![],
            None,
            Some(identity(20)),
        )?)?,
    ])
}

#[test]
fn every_family_has_stable_canonical_projection_and_noncanonical_json() -> TestResult {
    let mut payloads = first_payloads()?;
    payloads.extend(second_payloads()?);
    payloads.extend(materialized_payloads()?);
    assert_eq!(payloads.len(), 14);
    for payload in payloads {
        let first = neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payload,
            identity(50),
        )?;
        let replay = neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payload,
            identity(50),
        )?;
        assert_eq!(first.canonical_preserves, replay.canonical_preserves);
        assert_ne!(first.canonical_preserves, first.inspection_json);
        assert!(first.receipt.canonical_projection_observed);
        assert!(!first.receipt.protected_effect_executed);
        assert!(!first.receipt.persistence_authorized);
        assert!(!first.receipt.promotion_authorized);
        neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
            &first.canonical_preserves,
            &payload,
        )?;
    }
    Ok(())
}

// Public payload verification rejects malformed packed bytes instead of accepting them.
#[test]
fn payload_verification_rejects_empty_packed_bytes() -> TestResult {
    let payload = first_payloads()?
        .into_iter()
        .next()
        .expect("the first family fixture is present");
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(&[], &payload),
        Err(mismatch())
    );
    Ok(())
}

/// An integer whose length prefix is 2^64 - 1 and whose body is absent.
const OVERFLOWING_INTEGER: [u8; 11] = [
    0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
];

const fn payload_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: "neural-stream.memory-payload.v1",
        root_label: "MemoryPayloadV1",
    }
}

fn mismatch() -> neural_stream_memory_ir_shell::kamacite::error::Failure {
    neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
        "Preserves canonical content does not match the supplied typed artifact".to_string(),
    )
}

/// Canonical packed bytes of `packed` with one textual edit applied.
fn edited(
    packed: &[u8],
    from: &str,
    to: &str,
) -> Result<Vec<u8>, kamacite_core::PreservesCodecError> {
    let text = kamacite_core::canonicalize_preserves(
        packed,
        kamacite_core::PreservesSyntax::Packed,
        payload_schema(),
        kamacite_core::PreservesLimits::default(),
    )?
    .text_projection;
    assert_eq!(
        text.matches(from).count(),
        1,
        "{from} occurs once in {text}"
    );
    Ok(kamacite_core::canonicalize_preserves(
        text.replacen(from, to, 1).as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        payload_schema(),
        kamacite_core::PreservesLimits::default(),
    )?
    .packed_bytes)
}

/// `packed` with its one occurrence of `needle` replaced.
fn replace_once(packed: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let starts: Vec<usize> = packed
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(start, _)| start)
        .collect();
    assert_eq!(starts.len(), 1, "the replaced bytes occur exactly once");
    let mut changed = packed[..starts[0]].to_vec();
    changed.extend_from_slice(replacement);
    changed.extend_from_slice(&packed[starts[0] + needle.len()..]);
    changed
}

// Payload verification refuses canonical byte strings the producer never emits,
// including ones the pinned decoder reads as the expected value.
#[test]
fn payload_verification_refuses_bytes_the_producer_never_emits() -> TestResult {
    let payloads = first_payloads()?;
    let evidence = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[0],
        identity(50),
    )?;
    let claim = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[2],
        identity(50),
    )?;
    let reference = format!(
        "<ReferenceWire \"evidence\" \"evidence\" \"{}\">",
        "02".repeat(32)
    );
    let references = format!("[{reference}]");
    let reference_set = format!("#{{{reference}}}");
    for (payload, projection) in [(&payloads[0], &evidence), (&payloads[2], &claim)] {
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
                &projection.canonical_preserves,
                payload
            ),
            Ok(())
        );
    }
    let evidence = (&payloads[0], &evidence);
    let claim = (&payloads[2], &claim);
    let cases = [
        (
            evidence,
            "<Some \"execution\">",
            "<Some \"execution\" \"x\">",
        ),
        (evidence, "<Some \"execution\">", "<Some \"execution\" #t>"),
        (evidence, "\"value\" [] []", "\"value\" #{} []"),
        (claim, "\"value\" [] [", "\"value\" #{} ["),
        (claim, references.as_str(), reference_set.as_str()),
        (evidence, "<Some \"execution\">", "<Some \"assertion\">"),
    ];
    for ((payload, projection), from, to) in cases {
        let forged = edited(&projection.canonical_preserves, from, to)?;
        assert_ne!(forged, projection.canonical_preserves);
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
                &forged, payload
            ),
            Err(mismatch()),
            "{to}"
        );
    }
    Ok(())
}

// A length prefix that would overflow the pinned decoder is refused without a panic.
#[test]
fn payload_verification_refuses_an_overflowing_length_prefix() -> TestResult {
    let payloads = first_payloads()?;
    let evidence = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[0],
        identity(50),
    )?;
    let mut overflowing_string = vec![0xb1];
    overflowing_string.extend_from_slice(&OVERFLOWING_INTEGER[1..]);
    overflowing_string.extend_from_slice(b"value");
    let mut trailing = evidence.canonical_preserves.clone();
    trailing.push(0);
    for packed in [
        OVERFLOWING_INTEGER.to_vec(),
        replace_once(
            &evidence.canonical_preserves,
            b"\xb1\x05value",
            &overflowing_string,
        ),
        trailing,
    ] {
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
                &packed,
                &payloads[0]
            ),
            Err(mismatch())
        );
    }
    Ok(())
}

// Verification rebuilds the wire value from the admitted payload, so a hand-built
// wire value cannot vouch for its own bytes.
#[test]
fn payload_verification_rebuilds_the_expected_value_from_the_payload() -> TestResult {
    let payloads = first_payloads()?;
    let claim = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[2],
        identity(50),
    )?;
    let verified = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[3],
        identity(50),
    )?;
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
            &claim.canonical_preserves,
            &payloads[2]
        ),
        Ok(())
    );
    let mut other_family_identity = claim.value.clone();
    other_family_identity.family_identity = verified.value.family_identity.clone();
    let mut malformed_reference = claim.value.clone();
    malformed_reference.references[0].content_blake3 = "Z".to_string();
    let mut other_family_label = claim.value.clone();
    other_family_label.family = verified.value.family.clone();
    for forged in [
        other_family_identity,
        malformed_reference,
        other_family_label,
    ] {
        let packed = kamacite_core::encode_typed_preserves(
            &forged,
            payload_schema(),
            kamacite_core::PreservesLimits::default(),
        )?
        .packed_bytes;
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
                &packed,
                &payloads[2]
            ),
            Err(mismatch())
        );
    }
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::families::verify_payload_projection(
            &verified.canonical_preserves,
            &payloads[2]
        ),
        Err(mismatch())
    );
    Ok(())
}

// Projection refuses the all-zero policy identity, which names no policy.
#[test]
fn payload_projection_refuses_the_absent_policy_identity() -> TestResult {
    let payloads = first_payloads()?;
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payloads[0],
            identity(0)
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Payload(
                neural_stream_memory_ir_contracts_core::contracts::PayloadError::MissingIdentity
            )
        )
    );
    let mut last_byte_set = [0; 32];
    last_byte_set[31] = 1;
    for (policy, recorded) in [
        (identity(50), "32".repeat(32)),
        (
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(last_byte_set),
            format!("{}01", "00".repeat(31)),
        ),
    ] {
        let projection = neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payloads[0],
            policy,
        )?;
        assert_eq!(projection.receipt.policy_blake3, recorded);
    }
    Ok(())
}

// The canonical identity names the packed Preserves bytes and the receipt
// records it; the inspection identity names the exact JSON bytes.
#[test]
fn payload_canonical_identity_names_preserves_not_json() -> TestResult {
    let payloads = first_payloads()?;
    let projection = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payloads[2],
        identity(50),
    )?;
    assert_eq!(
        projection.canonical_identity,
        kamacite_core::CanonicalValueIdentity::compute(&projection.canonical_preserves)
    );
    let canonical = projection.canonical_identity.to_wire();
    assert_eq!(
        projection.receipt.canonical_identity,
        neural_stream_memory_ir_shell::kamacite::model::NominalIdentity {
            domain: "canonical-value".to_string(),
            algorithm: canonical.algorithm.clone(),
            hex: canonical.hex.as_str().to_string(),
        }
    );
    assert_eq!(
        projection.inspection_identity,
        kamacite_core::ProjectionIdentity::compute(&projection.inspection_json)
    );
    Ok(())
}
