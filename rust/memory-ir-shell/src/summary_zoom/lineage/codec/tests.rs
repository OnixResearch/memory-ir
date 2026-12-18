#[test]
fn decoded_manifest_with_missing_child_fails_without_panic()
-> Result<(), super::super::model::Error> {
    let wire = super::ManifestWire {
        schema: super::SCHEMA.to_string(),
        epoch: [1; 32],
        children: vec![],
        leaves: vec![super::LeafWire {
            child: [2; 32],
            source: [3; 32],
            start_bytes: 0,
            end_bytes: 1,
            chronology: 4,
        }],
        from: 4,
        until: 4,
        compiler_version: [5; 32],
        compiler_config: [6; 32],
        policy: [7; 32],
        authority: [8; 32],
        tests: vec![[9; 32]],
        known_loss: "detail lost".to_string(),
        uncertainty: "source truth unknown".to_string(),
        generation: None,
    };
    let bytes = super::legacy::encode_fixture(&wire)?;
    let candidate = super::decode_manifest(
        &bytes,
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([10; 32]),
    )?;
    assert_eq!(super::canonical_manifest(&candidate)?, bytes);
    assert_eq!(candidate.manifest, super::digest(&bytes));
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children),
    );
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryLineageV1")]
struct MalformedGeneration<'a> {
    schema: &'a str,
    epoch: [u8; 32],
    children: &'a [[u8; 32]],
    leaves: &'a [super::LeafWire],
    from: i64,
    until: i64,
    compiler_version: [u8; 32],
    compiler_config: [u8; 32],
    policy: [u8; 32],
    authority: [u8; 32],
    tests: &'a [[u8; 32]],
    known_loss: &'a str,
    uncertainty: &'a str,
    generation: &'static str,
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryLineageV1")]
struct UnknownTrailingField<'a> {
    schema: &'a str,
    epoch: [u8; 32],
    children: &'a [[u8; 32]],
    leaves: &'a [super::LeafWire],
    from: i64,
    until: i64,
    compiler_version: [u8; 32],
    compiler_config: [u8; 32],
    policy: [u8; 32],
    authority: [u8; 32],
    tests: &'a [[u8; 32]],
    known_loss: &'a str,
    uncertainty: &'a str,
    zz_future: &'a str,
}

fn unknown_trailing_field_bytes() -> Result<Vec<u8>, super::super::model::Error> {
    let historical = super::ManifestWire {
        schema: super::SCHEMA.to_string(),
        epoch: [1; 32],
        children: vec![[2; 32]],
        leaves: vec![super::LeafWire {
            child: [2; 32],
            source: [3; 32],
            start_bytes: 0,
            end_bytes: 1,
            chronology: 4,
        }],
        from: 4,
        until: 4,
        compiler_version: [5; 32],
        compiler_config: [6; 32],
        policy: [7; 32],
        authority: [8; 32],
        tests: vec![[9; 32]],
        known_loss: "detail lost".to_string(),
        uncertainty: "source truth unknown".to_string(),
        generation: None,
    };
    let extended = UnknownTrailingField {
        schema: &historical.schema,
        epoch: historical.epoch,
        children: &historical.children,
        leaves: &historical.leaves,
        from: historical.from,
        until: historical.until,
        compiler_version: historical.compiler_version,
        compiler_config: historical.compiler_config,
        policy: historical.policy,
        authority: historical.authority,
        tests: &historical.tests,
        known_loss: &historical.known_loss,
        uncertainty: &historical.uncertainty,
        zz_future: "extension that legacy decode must not discard",
    };
    Ok(kamacite_core::encode_typed_preserves(
        &extended,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes)
}

// Pins that a future trailing field is rejected during typed legacy decoding,
// before the historical re-encoding equality check can observe it.
#[test]
fn unknown_trailing_field_is_rejected_by_typed_legacy_decode()
-> Result<(), super::super::model::Error> {
    assert!(matches!(
        super::legacy::decode(&unknown_trailing_field_bytes()?),
        Err(super::super::model::Error::Canonical(
            kamacite_core::PreservesCodecError::TypedDecode(_)
        ))
    ));
    Ok(())
}

fn legacy_wire(schema: &str) -> super::ManifestWire {
    super::ManifestWire {
        schema: schema.to_string(),
        epoch: [1; 32],
        children: vec![[2; 32]],
        leaves: vec![super::LeafWire {
            child: [2; 32],
            source: [3; 32],
            start_bytes: 0,
            end_bytes: 1,
            chronology: 4,
        }],
        from: 4,
        until: 4,
        compiler_version: [5; 32],
        compiler_config: [6; 32],
        policy: [7; 32],
        authority: [8; 32],
        tests: vec![[9; 32]],
        known_loss: "detail lost".to_string(),
        uncertainty: "source truth unknown".to_string(),
        generation: None,
    }
}

// Pins refusal of a historical manifest naming any other schema, including
// the empty one, by the legacy reader itself and before any assertion.
#[test]
fn legacy_manifest_with_another_schema_is_refused_without_panic()
-> Result<(), super::super::model::Error> {
    let valid = super::legacy::encode_fixture(&legacy_wire(super::SCHEMA))?;
    assert!(super::legacy::decode(&valid).is_ok());
    for schema in ["", "x", "neural-stream.summary-lineage.v2"] {
        let bytes = super::legacy::encode_fixture(&legacy_wire(schema))?;
        assert!(
            matches!(
                super::legacy::decode(&bytes),
                Err(super::super::model::Error::Binding)
            ),
            "{schema:?}"
        );
        assert!(
            matches!(
                super::decode_manifest(&bytes, identity(10)),
                Err(super::super::model::Error::Binding)
            ),
            "{schema:?}"
        );
    }
    Ok(())
}

#[test]
fn malformed_generation_cannot_be_read_back_as_legacy() -> Result<(), super::super::model::Error> {
    let historical = super::ManifestWire {
        schema: super::SCHEMA.to_string(),
        epoch: [1; 32],
        children: vec![[2; 32]],
        leaves: vec![super::LeafWire {
            child: [2; 32],
            source: [3; 32],
            start_bytes: 0,
            end_bytes: 1,
            chronology: 4,
        }],
        from: 4,
        until: 4,
        compiler_version: [5; 32],
        compiler_config: [6; 32],
        policy: [7; 32],
        authority: [8; 32],
        tests: vec![[9; 32]],
        known_loss: "detail lost".to_string(),
        uncertainty: "source truth unknown".to_string(),
        generation: None,
    };
    let wire = MalformedGeneration {
        schema: &historical.schema,
        epoch: historical.epoch,
        children: &historical.children,
        leaves: &historical.leaves,
        from: historical.from,
        until: historical.until,
        compiler_version: historical.compiler_version,
        compiler_config: historical.compiler_config,
        policy: historical.policy,
        authority: historical.authority,
        tests: &historical.tests,
        known_loss: &historical.known_loss,
        uncertainty: &historical.uncertainty,
        generation: "malformed generation record",
    };
    let bytes = kamacite_core::encode_typed_preserves(
        &wire,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes;
    let packed = kamacite_core::canonicalize_preserves(
        &bytes,
        kamacite_core::PreservesSyntax::Packed,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?;
    assert!(kamacite_core::decode_typed_preserves::<super::ManifestWire>(&packed).is_err());
    assert!(super::legacy::decode(&bytes).is_err());
    assert!(
        super::decode_manifest(
            &bytes,
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([10; 32]),
        )
        .is_err()
    );
    Ok(())
}

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn mixed_record() -> neural_stream_memory_ir_core::summary_zoom::generation::Record {
    let input_manifest_bytes = b"mixed generation input manifest".to_vec();
    let output = b"candidate summary from two kinds of input".to_vec();
    let record = neural_stream_memory_ir_core::summary_zoom::generation::Record {
        repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            identity(10),
        ),
        input_manifest: super::digest(&input_manifest_bytes),
        input_manifest_bytes,
        input_children: vec![
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                artifact: "source-raw".to_string(),
                leaf: 0,
                recorded_minute: 9,
                valid_minute: 10,
            },
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
                artifact: "source-summary".to_string(),
                node_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                    identity(11),
                ),
                content: identity(12),
                manifest: identity(13),
                first_leaf: 1,
                last_leaf: 1,
            },
        ],
        raw_order: vec![0, 1],
        raw_artifacts: vec!["source-raw".to_string(), "source-under-summary".to_string()],
        template_identity: identity(14),
        template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
            framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
            prefix: b"prefix".to_vec(),
            separator: b"separator".to_vec(),
            suffix: b"suffix".to_vec(),
        },
        input_identity: identity(15),
        rendered_input: b"rendered mixed input".to_vec(),
        model_revision: identity(16),
        decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            max_output_tokens: 128,
            temperature_ppm: 0,
            top_p_ppm: 1_000_000,
            top_k: 20,
            seed: 17,
        },
        output_identity: super::digest(&output),
        output,
    };
    debug_assert_eq!(
        record.input_manifest,
        super::digest(&record.input_manifest_bytes)
    );
    debug_assert_eq!(record.output_identity, super::digest(&record.output));
    record
}

fn mixed_candidate() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(20)),
        content: identity(21),
        manifest: identity(22),
        children: vec![identity(23), identity(24)],
        leaves: vec![
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: identity(23),
                source: identity(25),
                start_bytes: 0,
                end_bytes: 3,
                chronology: 10,
            },
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: identity(24),
                source: identity(26),
                start_bytes: 0,
                end_bytes: 5,
                chronology: 20,
            },
        ],
        from: 10,
        until: 20,
        compiler_version: identity(27),
        compiler_config: identity(28),
        policy: identity(29),
        authority: identity(30),
        tests: vec![identity(31)],
        known_loss: "summarization loses detail".to_string(),
        uncertainty: "not a claim of source truth".to_string(),
        generation: Some(mixed_record()),
    }
}

#[test]
fn mixed_generated_manifest_roundtrips_and_rejects_shifted_bytes()
-> Result<(), super::super::model::Error> {
    let mut candidate = mixed_candidate();
    let bytes = super::canonical_manifest(&candidate)?;
    candidate.manifest = super::digest(&bytes);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
        Ok(())
    );
    let decoded = super::decode_manifest(&bytes, candidate.content)?;
    assert_eq!(
        decoded
            .generation
            .as_ref()
            .map(|record| &record.input_children),
        candidate
            .generation
            .as_ref()
            .map(|record| &record.input_children)
    );
    assert_eq!(
        decoded.generation.as_ref().map(|record| &record.output),
        candidate.generation.as_ref().map(|record| &record.output)
    );
    assert_eq!(decoded, candidate);
    assert_eq!(super::canonical_manifest(&decoded)?, bytes);
    assert!(super::decode_manifest(&bytes[1..], candidate.content).is_err());
    Ok(())
}

/// The mixed candidate with an input manifest of `length` copies of `byte`,
/// its digest rebound to those bytes.
fn candidate_with_input_manifest(
    length: usize,
    byte: u8,
) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    let mut candidate = mixed_candidate();
    if let Some(record) = candidate.generation.as_mut() {
        record.input_manifest_bytes = vec![byte; length];
        record.input_manifest = super::digest(&record.input_manifest_bytes);
    }
    candidate
}

/// The canonical manifest of `candidate`, and the candidate bound to it.
fn bound_manifest(
    mut candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<
    (
        Vec<u8>,
        neural_stream_memory_ir_core::summary_zoom::Candidate,
    ),
    super::super::model::Error,
> {
    let bytes = super::canonical_manifest(&candidate)?;
    candidate.manifest = super::digest(&bytes);
    Ok((bytes, candidate))
}

// Pins that an input manifest longer than the 4,096 items the shared Preserves
// limits allow one collection, as every eight-leaf root's is, still encodes and
// reads back: the record carries it one item per byte.
#[test]
fn input_manifest_past_shared_collection_limit_encodes_and_reads_back()
-> Result<(), super::super::model::Error> {
    for length in [4_096, 4_097] {
        let (bytes, candidate) = bound_manifest(candidate_with_input_manifest(length, b'x'))?;
        assert_eq!(
            super::decode_manifest(&bytes, candidate.content)?,
            candidate,
            "{length}"
        );
    }
    Ok(())
}

// Pins the lineage codec's limits at the longest byte field the structure
// check admits: an input manifest of exactly `MAX_BYTES` bytes, each with the
// longest packed encoding (two bytes per value), encodes and reads back, and
// one byte more is refused by the collection limit. The structure check refuses
// that unbound record as `MissingBinding` because this record's manifest digest
// is stale, so the size rule it would apply is not what that assertion shows;
// the codec assertion below is the size bound.
#[test]
fn input_manifest_at_admitted_maximum_encodes_and_one_more_byte_is_refused()
-> Result<(), super::super::model::Error> {
    let maximum = neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES;
    let (bytes, candidate) = bound_manifest(candidate_with_input_manifest(maximum, u8::MAX))?;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
        Ok(())
    );
    assert_eq!(
        super::decode_manifest(&bytes, candidate.content)?,
        candidate
    );
    let oversized = candidate_with_input_manifest(maximum + 1, u8::MAX);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_structure(&oversized),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::MissingBinding)
    );
    assert!(matches!(
        super::canonical_manifest(&oversized),
        Err(super::super::model::Error::Canonical(
            kamacite_core::PreservesCodecError::CollectionLimit { actual, limit }
        )) if (actual, limit) == (maximum + 1, maximum)
    ));
    Ok(())
}

fn tuple_text(byte: u8) -> String {
    let mut text = "<tuple".to_string();
    for _ in 0..32 {
        text.push(' ');
        text.push_str(&byte.to_string());
    }
    text.push('>');
    text
}

fn edited_manifest(
    bytes: &[u8],
    from: &str,
    to: &str,
) -> Result<Vec<u8>, super::super::model::Error> {
    let text = kamacite_core::canonicalize_preserves(
        bytes,
        kamacite_core::PreservesSyntax::Packed,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?
    .text_projection;
    assert_eq!(text.matches(from).count(), 1, "{from}");
    Ok(kamacite_core::canonicalize_preserves(
        text.replacen(from, to, 1).as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes)
}

// Pins that stored manifest bytes decode only when they are exactly the bytes
// the encoder writes for the decoded lineage: an extra field in an optional or
// enum record, a set in place of a sequence, or an explicit absent generation
// cannot stand for the same lineage.
#[test]
fn decoded_manifest_must_reencode_to_its_stored_bytes() -> Result<(), super::super::model::Error> {
    let generated = mixed_candidate();
    let bytes = super::canonical_manifest(&generated)?;
    let decoded = super::decode_manifest(&bytes, generated.content)?;
    assert_eq!(super::canonical_manifest(&decoded)?, bytes);
    let mut lineage_only = mixed_candidate();
    lineage_only.generation = None;
    let lineage_bytes = super::canonical_manifest(&lineage_only)?;
    assert!(super::decode_manifest(&lineage_bytes, lineage_only.content).is_ok());
    let tests = tuple_text(31);
    let variants = [
        edited_manifest(&bytes, "116]>>>", "116]> 0>>")?,
        edited_manifest(
            &bytes,
            "<Raw \"source-raw\" 0 9 10>",
            "<Raw \"source-raw\" 0 9 10 \"smuggled\">",
        )?,
        edited_manifest(&bytes, &format!("[{tests}]"), &format!("#{{{tests}}}"))?,
        edited_manifest(
            &bytes,
            "[\"source-raw\", \"source-under-summary\"]",
            "#{\"source-raw\", \"source-under-summary\"}",
        )?,
        edited_manifest(
            &lineage_bytes,
            "\"not a claim of source truth\">",
            "\"not a claim of source truth\" <None>>",
        )?,
    ];
    for (index, variant) in variants.iter().enumerate() {
        assert!(
            matches!(
                super::decode_manifest(variant, generated.content),
                Err(super::super::model::Error::Binding)
            ),
            "variant {index}"
        );
    }
    Ok(())
}

// An integer whose length prefix is 2^64 - 1: the pinned packed reader's
// unchecked length addition panics on it.
const OVERFLOWING_LENGTH: [u8; 11] = [
    0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
];

// Pins that stored bytes which panic the pinned decoder are refused as codec
// errors: a length prefix that overflows the packed reader, and a non-record
// value where an input-child record is expected.
#[test]
fn bytes_that_panic_the_decoder_are_refused_without_panic() -> Result<(), super::super::model::Error>
{
    for result in [
        super::decode_manifest(&OVERFLOWING_LENGTH, identity(10)).map(|_| ()),
        super::legacy::decode(&OVERFLOWING_LENGTH).map(|_| ()),
        super::decode_payload(&OVERFLOWING_LENGTH, &mixed_candidate()).map(|_| ()),
    ] {
        assert!(matches!(
            result,
            Err(super::super::model::Error::Canonical(
                kamacite_core::PreservesCodecError::Malformed(_)
            ))
        ));
    }
    let generated = mixed_candidate();
    let bytes = super::canonical_manifest(&generated)?;
    assert!(super::decode_manifest(&bytes, generated.content).is_ok());
    let non_record = edited_manifest(&bytes, "<Raw \"source-raw\" 0 9 10>", "1")?;
    assert!(matches!(
        super::decode_manifest(&non_record, generated.content),
        Err(super::super::model::Error::Canonical(
            kamacite_core::PreservesCodecError::TypedDecode(_)
        ))
    ));
    Ok(())
}

struct FailElementWrite {
    opened: bool,
}

impl std::io::Write for FailElementWrite {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if !self.opened && bytes == b"[" {
            self.opened = true;
            Ok(bytes.len())
        } else if self.opened && bytes == b"]" {
            Ok(bytes.len())
        } else {
            Err(std::io::Error::other(
                "deterministic element serializer failure",
            ))
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn serialization_result(value: &impl serde::Serialize) -> Result<(), serde_json::Error> {
    let mut serializer = serde_json::Serializer::new(FailElementWrite { opened: false });
    serde::Serialize::serialize(value, &mut serializer)
}

// Pins propagation of an identity element serialization failure.
#[test]
fn identity_sequence_propagates_element_failure() {
    let identities = [identity(1)];
    assert_eq!(
        serialization_result(&super::IdentitySeq(&identities))
            .expect_err("element write fails")
            .classify(),
        serde_json::error::Category::Io
    );
}

// Pins propagation of a leaf element serialization failure.
#[test]
fn leaf_sequence_propagates_element_failure() {
    let leaves = [neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: identity(2),
        source: identity(3),
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    }];
    assert_eq!(
        serialization_result(&super::LeafSeq(&leaves))
            .expect_err("element write fails")
            .classify(),
        serde_json::error::Category::Io
    );
}

fn candidate_for_reference_checks() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    let child = identity(1);
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(2)),
        content: identity(3),
        manifest: identity(4),
        children: vec![child],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child,
            source: identity(5),
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: identity(6),
        compiler_config: identity(7),
        policy: identity(8),
        authority: identity(9),
        tests: vec![identity(10)],
        known_loss: "detail compressed".to_string(),
        uncertainty: "source truth unverified".to_string(),
        generation: None,
    }
}

fn payload_wire_for(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> crate::kamacite::families::PayloadWire {
    use neural_stream_memory_ir_contracts_core::contracts::{
        ArtifactFamily, ArtifactReference, DomainText, PayloadDraft, ReferenceRole,
    };
    let payload =
        neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(PayloadDraft {
            schema_version: 1,
            content: DomainText::parse("fixture", "derived note").expect("content"),
            inputs: Vec::new(),
            references: vec![
                ArtifactReference::bind(
                    ReferenceRole::Evidence,
                    ArtifactFamily::Episode,
                    candidate.leaves[0].source,
                ),
                ArtifactReference::bind(
                    ReferenceRole::Compiler,
                    ArtifactFamily::SymbolicRule,
                    candidate.compiler_version,
                ),
                ArtifactReference::bind(
                    ReferenceRole::Policy,
                    ArtifactFamily::SymbolicRule,
                    candidate.policy,
                ),
                ArtifactReference::bind(
                    ReferenceRole::Test,
                    ArtifactFamily::Evidence,
                    candidate.tests[0],
                ),
            ],
            evidence_kind: None,
            attachment_identity: Some(candidate.manifest),
        })
        .expect("candidate payload");
    crate::kamacite::families::project_payload(&payload, candidate.policy)
        .expect("payload projection")
        .value
}

fn reference_wire(
    role: &str,
    family: &str,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> crate::kamacite::families::ReferenceWire {
    crate::kamacite::families::ReferenceWire {
        role: role.to_string(),
        expected_family: family.to_string(),
        content_blake3: blake3::Hash::from_bytes(identity.digest_bytes())
            .to_hex()
            .to_string(),
    }
}

// Pins that the payload lists exactly the candidate's references, each once,
// under its own role and family and in the encoder's order: an extra
// reference of any role, a repeated one, another family or role for a
// required identity, or another order is refused.
#[test]
fn payload_reference_predicate_refuses_any_reference_beyond_the_candidate() {
    let candidate = candidate_for_reference_checks();
    let valid = payload_wire_for(&candidate);
    assert_eq!((super::payload_references(&valid, &candidate),), (true,));
    let mut altered = Vec::new();
    for extra in [
        reference_wire("evidence", "episode", identity(99)),
        reference_wire("predecessor", "candidate-claim", identity(98)),
        reference_wire("policy", "symbolic-rule", identity(97)),
        valid.references[0].clone(),
    ] {
        let mut wire = valid.clone();
        wire.references.push(extra);
        altered.push(wire);
    }
    for (role, field, value) in [
        ("compiler", "family", "typed-skill"),
        ("policy", "role", "compiler"),
    ] {
        let mut wire = valid.clone();
        let reference = wire
            .references
            .iter_mut()
            .find(|reference| reference.role == role)
            .expect("required role");
        if field == "family" {
            reference.expected_family = value.to_string();
        } else {
            reference.role = value.to_string();
        }
        altered.push(wire);
    }
    let mut reordered = valid.clone();
    reordered.references.reverse();
    altered.push(reordered);
    for (index, wire) in altered.iter().enumerate() {
        assert_eq!(
            (super::payload_references(wire, &candidate),),
            (false,),
            "case {index}"
        );
    }
}

// Pins each ordered compiler, policy, test, and source evidence reference.
#[test]
fn payload_reference_predicate_requires_every_candidate_identity() {
    let candidate = candidate_for_reference_checks();
    let valid = payload_wire_for(&candidate);
    assert_eq!((super::payload_references(&valid, &candidate),), (true,));
    for role in ["compiler", "policy", "test", "evidence"] {
        let mut altered = valid.clone();
        let reference = altered
            .references
            .iter_mut()
            .find(|reference| reference.role == role)
            .expect("required role");
        reference.content_blake3 = blake3::Hash::from_bytes([99; 32]).to_hex().to_string();
        assert_eq!(
            (super::payload_references(&altered, &candidate),),
            (false,),
            "{role}"
        );
    }
}

// Pins the lineage limits' arithmetic: the structure check admits four byte
// fields of up to `MAX_BYTES` each, a packed value above 0x7f takes two bytes,
// so the record needs eight `MAX_BYTES` of input bytes and four `MAX_BYTES` of
// values. A future `MAX_BYTES` change that leaves these limits behind fails
// here rather than in a campaign.
#[test]
fn lineage_limits_cover_every_admitted_byte_field() {
    let maximum = neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES;
    let limits = super::limits();
    assert_eq!(limits.max_collection_items, maximum);
    assert_eq!(limits.max_values, 4 * maximum);
    assert_eq!(limits.max_input_bytes, 9 * maximum);
    assert_eq!(limits.max_output_bytes, 9 * maximum);
    assert!(limits.max_values >= 4 * maximum);
}
