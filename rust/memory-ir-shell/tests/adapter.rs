#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
struct EvidencePayload {
    claim: String,
    count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize)]
struct NonRoundTripPayload {
    value: bool,
}

impl serde::Serialize for NonRoundTripPayload {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut record = serializer.serialize_struct("NonRoundTripPayload", 1)?;
        serde::ser::SerializeStruct::serialize_field(&mut record, "value", &!self.value)?;
        serde::ser::SerializeStruct::end(record)
    }
}

fn artifact(
    source: &[u8],
) -> Result<
    neural_stream_memory_ir_contracts_core::MemoryArtifact<EvidencePayload>,
    neural_stream_memory_ir_shell::fixture::model::Error,
> {
    artifact_with_payload(
        source,
        EvidencePayload {
            claim: "bounded test claim".to_string(),
            count: 2,
        },
    )
}

fn artifact_with_payload<P>(
    source: &[u8],
    payload: P,
) -> Result<
    neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    neural_stream_memory_ir_shell::fixture::model::Error,
> {
    Ok(neural_stream_memory_ir_contracts_core::MemoryArtifact {
        schema_version: neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION,
        id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("artifact:test-evidence")?,
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Evidence,
        payload,
        modality: neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
        authority: neural_stream_memory_ir_contracts_core::Authority {
            owner: "test-owner".to_string(),
            scope: "test-scope".to_string(),
        },
        confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
            750_000,
        )?,
        salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(250_000)?,
        time: neural_stream_memory_ir_contracts_core::BitemporalFacts {
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(10),
                until: Some(20),
            },
            recorded_at: 30,
        },
        relationships: neural_stream_memory_ir_contracts_core::Relationships {
            derived_from: Vec::new(),
            supports: Vec::new(),
            contradicts: Vec::new(),
            supersedes: Vec::new(),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        compiler_version: "memory-ir-core/2".to_string(),
        policy_version: "memory-ir-policy/2".to_string(),
        content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(source).as_bytes(),
        ),
    })
}

type WireEnvelope =
    neural_stream_memory_ir_shell::kamacite::model::MemoryIrV2Envelope<serde_json::Value>;

fn adapter_envelope(
    payload: serde_json::Value,
) -> Result<WireEnvelope, Box<dyn std::error::Error>> {
    let projection = neural_stream_memory_ir_shell::kamacite::project::encode_artifact(
        &artifact_with_payload(BOUNDARY_SOURCE, payload)?,
        BOUNDARY_SOURCE,
    )?;
    Ok(projection.envelope)
}

const BOUNDARY_SOURCE: &[u8] = b"codec boundary source\n";

/// Verify `packed` against the boundary artifact that carries `payload`.
fn verify_boundary(
    packed: &[u8],
    payload: serde_json::Value,
) -> Result<
    Result<(), neural_stream_memory_ir_shell::kamacite::error::Failure>,
    Box<dyn std::error::Error>,
> {
    Ok(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            packed,
            &artifact_with_payload(BOUNDARY_SOURCE, payload)?,
            BOUNDARY_SOURCE,
        ),
    )
}

fn permissive_limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: 4_194_304,
        max_output_bytes: 4_194_304,
        max_depth: 128,
        max_collection_items: 8_192,
        max_atom_bytes: 524_288,
        max_values: 131_072,
    }
}

fn direct_artifacts(
    envelope: &WireEnvelope,
) -> Result<kamacite_core::CanonicalPreservesArtifact, Box<dyn std::error::Error>> {
    Ok(kamacite_core::encode_typed_preserves(
        envelope,
        kamacite_core::PreservesSchema {
            schema_version: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_SCHEMA,
            root_label: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_ROOT_LABEL,
        },
        permissive_limits(),
    )?)
}

fn string_array(
    fixed_count: usize,
    fixed: char,
    fixed_len: usize,
    tail: &str,
) -> serde_json::Value {
    let mut values =
        vec![serde_json::Value::String(fixed.to_string().repeat(fixed_len)); fixed_count];
    values.push(serde_json::Value::String(tail.to_string()));
    serde_json::Value::Array(values)
}

fn packed_at_size(target: usize) -> Result<(WireEnvelope, Vec<u8>), Box<dyn std::error::Error>> {
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    let mut low = 0usize;
    let mut high = 262_144usize;
    while low < high {
        let middle = low + (high - low) / 2;
        envelope.artifact.payload = string_array(4, 'x', 200_000, &"x".repeat(middle));
        if direct_artifacts(&envelope)?.packed_bytes.len() < target {
            low = middle + 1;
        } else {
            high = middle;
        }
    }

    for length in low.saturating_sub(4)..=low.saturating_add(4).min(262_144) {
        envelope.artifact.payload = string_array(4, 'x', 200_000, &"x".repeat(length));
        let packed = direct_artifacts(&envelope)?.packed_bytes;
        if packed.len() == target {
            return Ok((envelope, packed));
        }
    }
    panic!("could not create a canonical Preserves value of {target} bytes");
}

fn output_packed_at_size(
    target: usize,
) -> Result<(serde_json::Value, Vec<u8>), Box<dyn std::error::Error>> {
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    let mut low = 0usize;
    let mut high = 262_144usize;
    while low < high {
        let middle = low + (high - low) / 2;
        envelope.artifact.payload = string_array(7, 'x', 262_144, &"x".repeat(middle));
        if direct_artifacts(&envelope)?.packed_bytes.len() < target {
            low = middle + 1;
        } else {
            high = middle;
        }
    }

    for length in low.saturating_sub(4)..=low.saturating_add(4).min(262_144) {
        envelope.artifact.payload = string_array(7, 'x', 262_144, &"x".repeat(length));
        let packed = direct_artifacts(&envelope)?.packed_bytes;
        if packed.len() == target {
            return Ok((envelope.artifact.payload.clone(), packed));
        }
    }
    panic!("could not create a canonical Preserves value of {target} bytes");
}

fn nested_arrays(depth: usize) -> serde_json::Value {
    let mut value = serde_json::Value::Bool(true);
    for _ in 0..depth {
        value = serde_json::Value::Array(vec![value]);
    }
    value
}

fn values_payload(count: usize) -> serde_json::Value {
    let mut remaining = count;
    let mut groups = Vec::with_capacity(17);
    for _ in 0..17 {
        let group_count = remaining.min(4_095);
        groups.push(serde_json::Value::Array(vec![
            serde_json::Value::Bool(true);
            group_count
        ]));
        remaining -= group_count;
    }
    serde_json::Value::Array(groups)
}

fn exact_value_count_limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: 1_048_576,
        max_output_bytes: 2_097_152,
        max_depth: 64,
        max_collection_items: 4_096,
        max_atom_bytes: 262_144,
        max_values: 65_536,
    }
}

fn max_payload_leaves_at_value_limit() -> Result<usize, Box<dyn std::error::Error>> {
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    let mut low = 0usize;
    let mut high = 65_536usize;
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        envelope.artifact.payload = values_payload(middle);
        let packed = direct_artifacts(&envelope)?.packed_bytes;
        match kamacite_core::canonicalize_preserves(
            &packed,
            kamacite_core::PreservesSyntax::Packed,
            kamacite_core::PreservesSchema {
                schema_version: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_SCHEMA,
                root_label: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_ROOT_LABEL,
            },
            exact_value_count_limits(),
        ) {
            Ok(_) => low = middle,
            Err(kamacite_core::PreservesCodecError::ValueLimit { .. }) => high = middle - 1,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(low)
}

// The packed input limit accepts exactly 1,048,576 bytes and refuses one more.
#[test]
fn packed_input_limit_is_inclusive() -> Result<(), Box<dyn std::error::Error>> {
    let (at_limit, packed) = packed_at_size(1_048_576)?;
    assert_eq!(packed.len(), 1_048_576);
    assert_eq!(verify_boundary(&packed, at_limit.artifact.payload)?, Ok(()));

    let (over_limit, packed) = packed_at_size(1_048_577)?;
    assert_eq!(packed.len(), 1_048_577);
    assert_eq!(
        verify_boundary(&packed, over_limit.artifact.payload)?,
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
                "Preserves input size 1048577 exceeds limit 1048576".to_string()
            )
        )
    );
    Ok(())
}

// The output writer admits its exact cap before the smaller input cap rejects reparsing.
#[test]
fn preserves_output_writer_accepts_exact_limit() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"codec boundary source\n";
    let (payload, packed) = output_packed_at_size(2_097_152)?;
    assert_eq!(packed.len(), 2_097_152);
    let result = neural_stream_memory_ir_shell::kamacite::project::encode_artifact(
        &artifact_with_payload(source, payload)?,
        source,
    );
    let message = match result {
        Ok(_) => panic!("the smaller input limit must reject reparsing"),
        Err(neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(message)) => message,
        Err(error) => panic!("expected the later input-limit error, got {error}"),
    };
    assert_eq!(
        message.split_whitespace().take(4).collect::<Vec<_>>(),
        vec!["Preserves", "input", "size", "2097152"]
    );
    Ok(())
}

// A single byte above the output cap fails before the later input-size check.
#[test]
fn preserves_output_writer_rejects_next_byte() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"codec boundary source\n";
    let (payload, packed) = output_packed_at_size(2_097_153)?;
    assert_eq!(packed.len(), 2_097_153);
    let result = neural_stream_memory_ir_shell::kamacite::project::encode_artifact(
        &artifact_with_payload(source, payload)?,
        source,
    );
    let error = match result {
        Ok(_) => panic!("the output writer must reject its first over-limit byte"),
        Err(error) => error,
    };
    assert_eq!(
        error,
        neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
            "Preserves output size 2097153 exceeds limit 2097152".to_string()
        )
    );
    Ok(())
}

// The decoder admits depth 64 and rejects depth 65 without another invalid field.
#[test]
fn preserves_depth_limit_is_inclusive() -> Result<(), Box<dyn std::error::Error>> {
    let mut at_limit = adapter_envelope(nested_arrays(61))?;
    let packed = direct_artifacts(&at_limit)?.packed_bytes;
    assert_eq!(
        verify_boundary(&packed, at_limit.artifact.payload.clone())?,
        Ok(())
    );

    at_limit.artifact.payload = nested_arrays(62);
    let packed = direct_artifacts(&at_limit)?.packed_bytes;
    assert_eq!(
        verify_boundary(&packed, at_limit.artifact.payload)?,
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
                "Preserves value depth 65 exceeds limit 64".to_string()
            )
        )
    );
    Ok(())
}

// A sequence may contain 4,096 items but no more.
#[test]
fn preserves_collection_limit_is_inclusive() -> Result<(), Box<dyn std::error::Error>> {
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    for (count, expected) in [
        (4_096, Ok(())),
        (
            4_097,
            Err(
                neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
                    "Preserves collection size 4097 exceeds limit 4096".to_string(),
                ),
            ),
        ),
    ] {
        envelope.artifact.payload =
            serde_json::Value::Array(vec![serde_json::Value::Bool(true); count]);
        let packed = direct_artifacts(&envelope)?.packed_bytes;
        assert_eq!(
            verify_boundary(&packed, envelope.artifact.payload.clone())?,
            expected
        );
    }
    Ok(())
}

// An atom of 262,144 bytes is admitted; a 262,145-byte atom is rejected.
#[test]
fn preserves_atom_limit_is_inclusive() -> Result<(), Box<dyn std::error::Error>> {
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    for (length, expected) in [
        (262_144, Ok(())),
        (
            262_145,
            Err(
                neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
                    "Preserves atom size 262145 exceeds limit 262144".to_string(),
                ),
            ),
        ),
    ] {
        envelope.artifact.payload = serde_json::Value::String("x".repeat(length));
        let packed = direct_artifacts(&envelope)?.packed_bytes;
        assert_eq!(
            verify_boundary(&packed, envelope.artifact.payload.clone())?,
            expected
        );
    }
    Ok(())
}

// The complete envelope admits exactly 65,536 values and rejects its next value.
#[test]
fn preserves_value_count_limit_is_inclusive() -> Result<(), Box<dyn std::error::Error>> {
    let accepted_count = max_payload_leaves_at_value_limit()?;
    let mut envelope = adapter_envelope(serde_json::Value::Null)?;
    envelope.artifact.payload = values_payload(accepted_count);
    let packed = direct_artifacts(&envelope)?.packed_bytes;
    assert!(
        kamacite_core::canonicalize_preserves(
            &packed,
            kamacite_core::PreservesSyntax::Packed,
            kamacite_core::PreservesSchema {
                schema_version: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_SCHEMA,
                root_label: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_ROOT_LABEL,
            },
            exact_value_count_limits(),
        )
        .is_ok()
    );
    assert_eq!(
        verify_boundary(&packed, envelope.artifact.payload.clone())?,
        Ok(())
    );

    envelope.artifact.payload = values_payload(accepted_count + 1);
    let packed = direct_artifacts(&envelope)?.packed_bytes;
    assert_eq!(
        verify_boundary(&packed, envelope.artifact.payload)?,
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
                "Preserves value count 65537 exceeds limit 65536".to_string()
            )
        )
    );
    Ok(())
}

// Artifact relationships use stable lexical identity order on the wire.
#[test]
fn relationship_ids_are_sorted_in_the_wire_projection() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let mut candidate = artifact(source)?;
    candidate.relationships.derived_from = vec![
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("artifact:z")
            .expect("valid test artifact ID"),
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("artifact:a")
            .expect("valid test artifact ID"),
    ];
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    assert_eq!(
        projection.envelope.artifact.derived_from,
        vec!["artifact:a".to_string(), "artifact:z".to_string()]
    );
    Ok(())
}

// Each epistemic modality has its exact canonical wire spelling.
#[test]
fn modality_wire_labels_are_exact() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let cases = [
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
            "observed",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Asserted,
            "asserted",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Inferred,
            "inferred",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Hypothesized,
            "hypothesized",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Predicted,
            "predicted",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Commanded,
            "commanded",
        ),
        (
            neural_stream_memory_ir_contracts_core::EpistemicModality::Verified,
            "verified",
        ),
    ];
    for (modality, expected) in cases {
        let mut candidate = artifact(source)?;
        candidate.modality = modality;
        let projection =
            neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
        assert_eq!(projection.envelope.artifact.modality, expected);
    }
    Ok(())
}

// Each publication status has its exact canonical wire spelling.
#[test]
fn status_wire_labels_are_exact() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let cases = [
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            "candidate",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            "active",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid,
            "invalid",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
            "retracted",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded,
            "superseded",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted,
            "tainted",
        ),
        (
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled,
            "disabled",
        ),
    ];
    for (status, expected) in cases {
        let mut candidate = artifact(source)?;
        candidate.status = status;
        let projection =
            neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
        assert_eq!(projection.envelope.artifact.status, expected);
    }
    Ok(())
}

#[test]
fn packed_preserves_is_canonical_and_json_is_inspection_only()
-> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let candidate = artifact(source)?;
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    neural_stream_memory_ir_shell::kamacite::project::verify_projection(
        &projection.canonical_preserves,
        &candidate,
        source,
    )?;
    assert!(!projection.canonical_preserves.is_empty());
    assert!(!projection.receipt_preserves.is_empty());
    assert!(projection.receipt.canonical_projection_observed);
    assert!(!projection.receipt.protected_effect_executed);
    assert!(!projection.receipt.publication_authorized);

    let inspection: serde_json::Value = serde_json::from_slice(&projection.inspection_json)?;
    assert_eq!(inspection["canonical_role"], "packed-preserves");
    let compact = serde_json::to_vec(&inspection)?;
    assert_ne!(compact, projection.inspection_json);
    assert_eq!(
        projection.canonical_identity,
        kamacite_core::CanonicalValueIdentity::compute(&projection.canonical_preserves)
    );
    Ok(())
}

#[test]
fn mismatched_source_bytes_fail_before_projection() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let result = neural_stream_memory_ir_shell::kamacite::project::encode_artifact(
        &artifact(source)?,
        b"changed source\n",
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::kamacite::error::Failure::SourceIdentityMismatch { .. })
    ));
    Ok(())
}

#[test]
fn noncanonical_or_changed_packed_bytes_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let candidate = artifact(source)?;
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    let mut changed = projection.canonical_preserves.clone();
    changed.push(0);
    assert!(matches!(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            &changed, &candidate, source
        ),
        Err(neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(_))
    ));
    Ok(())
}

fn mismatch() -> neural_stream_memory_ir_shell::kamacite::error::Failure {
    neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
        "Preserves canonical content does not match the supplied typed artifact".to_string(),
    )
}

/// Canonical packed envelope bytes of `packed` with one textual edit applied.
fn edited_envelope(
    packed: &[u8],
    from: &str,
    to: &str,
) -> Result<Vec<u8>, kamacite_core::PreservesCodecError> {
    let schema = kamacite_core::PreservesSchema {
        schema_version: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_SCHEMA,
        root_label: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_ROOT_LABEL,
    };
    let text = kamacite_core::canonicalize_preserves(
        packed,
        kamacite_core::PreservesSyntax::Packed,
        schema,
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
        schema,
        kamacite_core::PreservesLimits::default(),
    )?
    .packed_bytes)
}

// Envelope verification refuses canonical byte strings the producer never emits,
// including ones the pinned decoder reads as the expected envelope.
#[test]
fn projection_verification_refuses_bytes_the_producer_never_emits()
-> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let candidate = artifact(source)?;
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            &projection.canonical_preserves,
            &candidate,
            source
        ),
        Ok(())
    );
    for (from, to) in [
        ("<Some 10>", "<Some 10 \"x\">"),
        ("<Some 20>", "<Some 20 #f>"),
        ("30 [] [] [] []", "30 #{} [] [] []"),
        ("30 [] [] [] []", "30 [] #{} [] []"),
        ("<Some 10>", "<Some 11>"),
    ] {
        let forged = edited_envelope(&projection.canonical_preserves, from, to)?;
        assert_ne!(forged, projection.canonical_preserves);
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::project::verify_projection(
                &forged, &candidate, source
            ),
            Err(mismatch()),
            "{to}"
        );
    }
    Ok(())
}

// A length prefix that would overflow the pinned decoder is refused without a panic.
#[test]
fn projection_verification_refuses_an_overflowing_length_prefix()
-> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let candidate = artifact(source)?;
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    let claim = b"bounded test claim";
    let mut string = vec![0xb1, 18];
    string.extend_from_slice(claim);
    let mut overflowing_string = vec![0xb1];
    overflowing_string.extend_from_slice(&OVERFLOWING_INTEGER[1..]);
    overflowing_string.extend_from_slice(claim);
    for packed in [
        OVERFLOWING_INTEGER.to_vec(),
        replace_once(
            &projection.canonical_preserves,
            &string,
            &overflowing_string,
        ),
    ] {
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::project::verify_projection(
                &packed, &candidate, source
            ),
            Err(mismatch())
        );
    }
    Ok(())
}

fn packed_envelope(
    envelope: &neural_stream_memory_ir_shell::kamacite::model::MemoryIrV2Envelope<EvidencePayload>,
) -> Result<Vec<u8>, kamacite_core::PreservesCodecError> {
    Ok(kamacite_core::encode_typed_preserves(
        envelope,
        kamacite_core::PreservesSchema {
            schema_version: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_SCHEMA,
            root_label: neural_stream_memory_ir_shell::kamacite::model::PRESERVES_ROOT_LABEL,
        },
        kamacite_core::PreservesLimits::default(),
    )?
    .packed_bytes)
}

// Verification rebuilds the envelope from the artifact and its source bytes, so a
// hand-built envelope cannot vouch for its own bytes.
#[test]
fn projection_verification_rebuilds_the_envelope_from_the_artifact_and_source()
-> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let changed_source = b"changed source\n";
    let candidate = artifact(source)?;
    let projection =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source)?;
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            &projection.canonical_preserves,
            &candidate,
            source
        ),
        Ok(())
    );
    let mut other_digest = projection.envelope.clone();
    other_digest.source.content_blake3 = blake3::hash(changed_source).to_hex().to_string();
    let mut without_non_claims = projection.envelope.clone();
    without_non_claims.non_claims.clear();
    for forged in [other_digest, without_non_claims] {
        assert_eq!(
            neural_stream_memory_ir_shell::kamacite::project::verify_projection(
                &packed_envelope(&forged)?,
                &candidate,
                source
            ),
            Err(mismatch())
        );
    }

    let mut backward = artifact(source)?;
    backward.time.valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
        from: Some(20),
        until: Some(10),
    };
    let mut backward_envelope = projection.envelope.clone();
    backward_envelope.artifact.valid_from = Some(20);
    backward_envelope.artifact.valid_until = Some(10);
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            &packed_envelope(&backward_envelope)?,
            &backward,
            source
        ),
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Domain(
                neural_stream_memory_ir_contracts_core::DomainError::InvalidValidTime {
                    from: 20,
                    until: 10
                }
            )
        )
    );
    assert_eq!(
        neural_stream_memory_ir_shell::kamacite::project::verify_projection(
            &projection.canonical_preserves,
            &candidate,
            changed_source
        ),
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::SourceIdentityMismatch {
                expected: blake3::hash(source).to_hex().to_string(),
                observed: blake3::hash(changed_source).to_hex().to_string(),
            }
        )
    );
    Ok(())
}

// Typed projection rejects a serde payload whose encoded value changes on decode.
#[test]
fn typed_projection_rejects_a_non_roundtripping_payload() -> Result<(), Box<dyn std::error::Error>>
{
    let source = b"typed evidence source\n";
    let candidate = artifact_with_payload(source, NonRoundTripPayload { value: true })?;
    let result =
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source);
    let error = match result {
        Ok(_) => panic!("the changed typed value must not be projected"),
        Err(error) => error,
    };
    assert_eq!(
        error,
        neural_stream_memory_ir_shell::kamacite::error::Failure::Preserves(
            "Preserves canonical content does not match the supplied typed artifact".to_string()
        )
    );
    Ok(())
}

#[test]
fn domain_rejection_is_not_relabelled_as_codec_failure() -> Result<(), Box<dyn std::error::Error>> {
    let source = b"typed evidence source\n";
    let mut candidate = artifact(source)?;
    candidate.schema_version = 3;
    assert!(matches!(
        neural_stream_memory_ir_shell::kamacite::project::encode_artifact(&candidate, source),
        Err(
            neural_stream_memory_ir_shell::kamacite::error::Failure::Domain(
                neural_stream_memory_ir_contracts_core::DomainError::UnsupportedSchema {
                    expected: 2,
                    observed: 3
                }
            )
        )
    ));
    Ok(())
}

#[test]
fn direct_positive_and_negative_controls_pass() -> Result<(), Box<dyn std::error::Error>> {
    let controls = neural_stream_memory_ir_shell::fixture::evaluate_controls()?;
    assert!(controls.all_passed());
    Ok(())
}

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(rename = "UntrustedProbe")]
struct UntrustedProbe {
    label: String,
    kind: ProbeKind,
}

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
enum ProbeKind {
    Raw(u64),
}

/// An integer whose length prefix is 2^64 - 1 and whose body is absent.
const OVERFLOWING_INTEGER: [u8; 11] = [
    0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
];

const fn untrusted_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: "neural-stream.memory-ir-untrusted-probe.v1",
        root_label: "UntrustedProbe",
    }
}

fn decode_probe(packed: &[u8]) -> Result<UntrustedProbe, kamacite_core::PreservesCodecError> {
    neural_stream_memory_ir_shell::kamacite::codec::decode_untrusted(
        packed,
        untrusted_schema(),
        kamacite_core::PreservesLimits::default(),
    )
}

fn probe_from_text(text: &str) -> Result<Vec<u8>, kamacite_core::PreservesCodecError> {
    Ok(kamacite_core::canonicalize_preserves(
        text.as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        untrusted_schema(),
        kamacite_core::PreservesLimits::default(),
    )?
    .packed_bytes)
}

fn replace_once(bytes: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let starts: Vec<usize> = bytes
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(start, _)| start)
        .collect();
    assert_eq!(starts.len(), 1, "the replaced bytes occur exactly once");
    let mut changed = bytes[..starts[0]].to_vec();
    changed.extend_from_slice(replacement);
    changed.extend_from_slice(&bytes[starts[0] + needle.len()..]);
    changed
}

// Untrusted decoding returns the typed value of a valid canonical encoding.
#[test]
fn untrusted_decoding_returns_a_valid_typed_value() -> Result<(), Box<dyn std::error::Error>> {
    let value = UntrustedProbe {
        label: "x".to_string(),
        kind: ProbeKind::Raw(7),
    };
    let packed = kamacite_core::encode_typed_preserves(
        &value,
        untrusted_schema(),
        kamacite_core::PreservesLimits::default(),
    )?
    .packed_bytes;
    assert_eq!(packed, probe_from_text("<UntrustedProbe \"x\" <Raw 7>>")?);
    assert_eq!(decode_probe(&packed), Ok(value));
    Ok(())
}

// A length prefix that overflows the pinned packed reader is refused, not a panic.
#[test]
fn untrusted_decoding_refuses_an_overflowing_length_prefix()
-> Result<(), Box<dyn std::error::Error>> {
    let refused = Err(kamacite_core::PreservesCodecError::Malformed(
        "the pinned packed decoder panicked".to_string(),
    ));
    assert_eq!(decode_probe(&OVERFLOWING_INTEGER), refused);
    let valid = probe_from_text("<UntrustedProbe \"x\" <Raw 7>>")?;
    let mut overflowing_string = vec![0xb1];
    overflowing_string.extend_from_slice(&OVERFLOWING_INTEGER[1..]);
    overflowing_string.push(b'x');
    let inside = replace_once(&valid, &[0xb1, 0x01, b'x'], &overflowing_string);
    assert_eq!(decode_probe(&inside), refused);
    let mut truncated = valid.clone();
    truncated.truncate(valid.len() - 1);
    assert!(matches!(
        decode_probe(&truncated),
        Err(kamacite_core::PreservesCodecError::Malformed(message))
            if message != "the pinned packed decoder panicked"
    ));
    Ok(())
}

// A non-record value where an enum is expected is refused, not a panic.
#[test]
fn untrusted_decoding_refuses_a_non_record_enum_value() -> Result<(), Box<dyn std::error::Error>> {
    let refused = Err(kamacite_core::PreservesCodecError::TypedDecode(
        "the pinned typed decoder panicked".to_string(),
    ));
    for text in [
        "<UntrustedProbe \"x\" 1>",
        "<UntrustedProbe \"x\" \"Raw\">",
        "<UntrustedProbe \"x\" [7]>",
    ] {
        assert_eq!(decode_probe(&probe_from_text(text)?), refused, "{text}");
    }
    assert!(matches!(
        decode_probe(&probe_from_text("<UntrustedProbe \"x\" <Other 7>>")?),
        Err(kamacite_core::PreservesCodecError::TypedDecode(message))
            if message != "the pinned typed decoder panicked"
    ));
    Ok(())
}
