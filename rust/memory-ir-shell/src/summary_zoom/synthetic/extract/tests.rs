use super::*;
use std::os::unix::fs::DirBuilderExt;

fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn private_root() -> (std::path::PathBuf, std::fs::File) {
    // Tests run as threads of one process and can read the same wall-clock
    // nanosecond, so a per-process serial keeps their roots distinct.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-extract-{}-{}-{}",
            std::process::id(),
            super::super::clock::wall_unix_ns().expect("fresh fixture nonce"),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("test-owned private arm root");
    let directory = std::fs::File::open(&root).expect("private root descriptor");
    (root, directory)
}

fn fixture_candidate() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(12)),
        content: identity(13),
        manifest: identity(14),
        children: vec![identity(15)],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: identity(15),
            source: identity(16),
            start_bytes: 0,
            end_bytes: 5,
            chronology: 3,
        }],
        from: 3,
        until: 3,
        compiler_version: identity(17),
        compiler_config: identity(18),
        policy: identity(19),
        authority: identity(20),
        tests: vec![identity(21)],
        known_loss: "bounded fixture".into(),
        uncertainty: "no source truth".into(),
        generation: None,
    }
}

fn packed_manifest() -> Vec<u8> {
    super::super::super::lineage::canonical_manifest(&fixture_candidate())
        .expect("reviewed packed Preserves manifest")
}

/// The encoder's bytes of the denied payload attached to manifest `raw`.
fn denied_payload(raw: &[u8]) -> Vec<u8> {
    let payload = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "forged candidate text",
                "Adversarial omitted-child source coverage",
            )
            .expect("bounded fixture text"),
            inputs: Vec::new(),
            references: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
                    neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                    identity(16),
                ),
            ],
            evidence_kind: None,
            attachment_identity: Some(super::super::super::lineage::codec::digest(raw)),
        },
    )
    .expect("reviewed fixture candidate payload");
    crate::kamacite::families::canonical_payload(&payload)
        .expect("canonical candidate payload")
        .canonical_preserves
}

/// `bytes` with text edits applied to their canonical text form, packed again.
fn edited(bytes: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let mut text = kamacite_core::canonicalize_preserves(
        bytes,
        kamacite_core::PreservesSyntax::Packed,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("canonical payload")
    .text_projection;
    for (from, to) in edits {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replacen(from, to, 1);
    }
    kamacite_core::canonicalize_preserves(
        text.as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("edited payload stays canonical Preserves")
    .packed_bytes
}

fn check_payload(root: &std::path::Path, directory: &std::fs::File, raw: &[u8]) {
    super::super::audit::write_private(directory, FORGED_PAYLOAD, &denied_payload(raw))
        .expect("persist denied payload with attachment");
    let decoded_payload = omitted_payload(root).expect("typed denied payload");
    assert_eq!(
        decoded_payload.attachment_blake3,
        blake3::hash(raw).to_hex().as_str()
    );
    assert_eq!(decoded_payload.references.len(), 1);
    assert_eq!(decoded_payload.references[0].content_blake3, hex([16; 32]));
}

fn check_committed(root: &std::path::Path, directory: &std::fs::File, raw: &[u8]) {
    let committed = CommitWire {
        parent: [1; 32],
        epoch: [22; 32],
        artifact: "synthetic-child".into(),
        admission: [2; 32],
        transaction: [3; 32],
        role: "derived-summary".into(),
        source_role: "model".into(),
        synthetic_minute: 60,
        wall_unix_ns: 1000,
        content: b"actual candidate content".to_vec(),
        manifest: raw.to_vec(),
    };
    let name = format!("commit-{}", hex([22; 32]));
    super::super::audit::write_private(
        directory,
        &name,
        &serde_json::to_vec(&committed).expect("canonical commit"),
    )
    .expect("persist canonical commit proof");
    let extracted = effect(root, &name).expect("persisted typed candidate");
    assert_eq!(
        extracted.commit.expect("commit facts").artifact,
        "synthetic-child"
    );
    assert_eq!(
        extracted.content_blake3,
        Some(blake3::hash(&committed.content).to_hex().to_string())
    );
    assert_eq!(extracted.leaves[0].child, hex([15; 32]));
}

#[test]
fn reviewed_packed_manifest_projects_leaves_and_rejects_tamper() {
    let (root, directory) = private_root();
    let raw = packed_manifest();
    super::super::audit::write_private(&directory, FORGED, &raw)
        .expect("persist exact forged lineage proof");
    let extracted = effect(&root, FORGED).expect("typed read-only extraction");
    assert_eq!(extracted.file_name, FORGED);
    assert_eq!(extracted.epoch, hex([12; 32]));
    assert_eq!(extracted.leaves.len(), 1);
    assert_eq!(extracted.leaves[0].source, hex([16; 32]));
    assert_eq!(extracted.leaves[0].chronology, 3);
    assert_eq!(
        extracted.manifest_blake3,
        blake3::hash(&raw).to_hex().as_str()
    );
    check_payload(&root, &directory, &raw);
    check_committed(&root, &directory, &raw);
    assert!(effect(&root, "../foreign").is_err());
    std::fs::remove_file(root.join(FORGED)).expect("remove only test-owned proof");
    super::super::audit::write_private(&directory, FORGED, &raw[1..])
        .expect("persist corrupted packed proof");
    assert!(effect(&root, FORGED).is_err());
    std::fs::remove_dir_all(root).expect("remove only test-owned private fixture");
}

// Pins that the denied payload is read only as its own encoding: bytes that
// panic the pinned decoder, a family version written as text, an extra field
// in the optional attachment and the references written as a set are refused,
// and the encoder's bytes still read.
#[test]
fn denied_payload_is_read_only_as_its_own_encoding() {
    let (root, directory) = private_root();
    let genuine = denied_payload(&packed_manifest());
    let overflowing = [
        0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
    ];
    let cases = [
        (
            overflowing.to_vec(),
            "reviewed Kamacite payload canonicalization failed",
        ),
        (
            edited(
                &genuine,
                &[("\"candidate-claim\" 1 ", "\"candidate-claim\" \"1\" ")],
            ),
            "reviewed Kamacite denied payload decoding failed",
        ),
        (
            edited(&genuine, &[("\">>", "\" 0>>")]),
            "denied payload was not canonical packed Preserves",
        ),
        (
            edited(
                &genuine,
                &[
                    ("[<ReferenceWire", "#{<ReferenceWire"),
                    (">] <None>", ">} <None>"),
                ],
            ),
            "denied payload was not canonical packed Preserves",
        ),
        (genuine.clone(), ""),
    ];
    for (bytes, refusal) in cases {
        if root.join(FORGED_PAYLOAD).exists() {
            std::fs::remove_file(root.join(FORGED_PAYLOAD))
                .expect("remove only test-owned denied payload");
        }
        super::super::audit::write_private(&directory, FORGED_PAYLOAD, &bytes)
            .expect("persist denied payload");
        let read = omitted_payload(&root);
        if refusal.is_empty() {
            assert_eq!(
                read.map(|facts| facts.payload_blake3),
                Ok(blake3::hash(&genuine).to_hex().to_string())
            );
        } else {
            assert_eq!(read.err().as_deref(), Some(refusal));
        }
    }
    std::fs::remove_dir_all(root).expect("remove only test-owned private fixture");
}

#[test]
fn malformed_packed_lineage_cannot_claim_aligned_source_facts() {
    let (root, directory) = private_root();
    let raw = packed_manifest();
    let candidate = super::super::super::lineage::codec::decode_manifest(&raw, identity(13))
        .expect("decode valid packed fixture");

    let mut missing_child = candidate.clone();
    missing_child.children.clear();
    let packed = super::super::super::lineage::canonical_manifest(&missing_child)
        .expect("canonical malformed manifest");
    super::super::audit::write_private(&directory, FORGED, &packed)
        .expect("persist malformed source roster");
    assert!(effect(&root, FORGED).is_err());

    std::fs::remove_file(root.join(FORGED)).expect("remove only test-owned malformed manifest");
    let mut invalid_span = candidate;
    invalid_span.leaves[0].end_bytes = invalid_span.leaves[0].start_bytes;
    let packed = super::super::super::lineage::canonical_manifest(&invalid_span)
        .expect("canonical malformed span manifest");
    super::super::audit::write_private(&directory, FORGED, &packed)
        .expect("persist invalid source span");
    assert!(effect(&root, FORGED).is_err());
    std::fs::remove_dir_all(root).expect("remove only test-owned private fixture");
}

fn commit_bytes(change: fn(&mut CommitWire)) -> Vec<u8> {
    let mut committed = CommitWire {
        parent: [1; 32],
        epoch: [22; 32],
        artifact: "synthetic-child".into(),
        admission: [2; 32],
        transaction: [3; 32],
        role: "derived-summary".into(),
        source_role: "model".into(),
        synthetic_minute: 60,
        wall_unix_ns: 1000,
        content: b"actual candidate content".to_vec(),
        manifest: packed_manifest(),
    };
    change(&mut committed);
    serde_json::to_vec(&committed).expect("canonical commit")
}

// The all-zero digest is the absent identity: the runner never commits or
// forges a lineage that carries one, so none is reported as a fact.
#[test]
fn absent_identities_are_refused_not_reported_as_facts() {
    let (root, directory) = private_root();
    let persist = |name: &str, bytes: &[u8]| {
        if root.join(name).exists() {
            std::fs::remove_file(root.join(name)).expect("replace only test-owned effect");
        }
        super::super::audit::write_private(&directory, name, bytes).expect("persist effect");
    };
    let absent = || Err("decoded lineage carries an absent identity".to_string());
    let name = format!("commit-{}", hex([22; 32]));
    let commit_changes: [fn(&mut CommitWire); 4] = [
        |_| (),
        |wire| wire.parent = [0; 32],
        |wire| wire.admission = [0; 32],
        |wire| wire.transaction = [0; 32],
    ];
    for (index, change) in commit_changes.into_iter().enumerate() {
        persist(&name, &commit_bytes(change));
        let expected = if index == 0 {
            Ok(name.clone())
        } else {
            absent()
        };
        let read = effect(&root, &name).map(|facts| facts.file_name);
        assert_eq!(read, expected, "commit change {index}");
    }
    let zero_epoch = format!("commit-{}", "0".repeat(64));
    persist(&zero_epoch, &commit_bytes(|wire| wire.epoch = [0; 32]));
    assert_eq!(
        effect(&root, &zero_epoch).map(|facts| facts.file_name),
        Err("extractor requires a canonical private arm root and fixed effect name".to_string())
    );
    // A nonzero name with an all-zero epoch is refused by the name/epoch
    // binding, so an absent epoch is never reported as a fact under any name.
    let forged_epoch = format!("commit-{}", hex([24; 32]));
    persist(&forged_epoch, &commit_bytes(|wire| wire.epoch = [0; 32]));
    assert_eq!(
        effect(&root, &forged_epoch).map(|facts| facts.file_name),
        Err("canonical commit metadata changed".to_string())
    );
    let other_epoch = format!("commit-{}", hex([23; 32]));
    persist(&other_epoch, &commit_bytes(|wire| wire.epoch = [22; 32]));
    assert_eq!(
        effect(&root, &other_epoch).map(|facts| facts.file_name),
        Err("canonical commit metadata changed".to_string())
    );
    let manifest_changes: [fn(&mut neural_stream_memory_ir_core::summary_zoom::Candidate); 7] = [
        |_| (),
        |candidate| {
            candidate.epoch =
                neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(0));
        },
        |candidate| candidate.compiler_version = identity(0),
        |candidate| candidate.compiler_config = identity(0),
        |candidate| candidate.policy = identity(0),
        |candidate| candidate.authority = identity(0),
        |candidate| candidate.tests = vec![identity(21), identity(0)],
    ];
    for (index, change) in manifest_changes.into_iter().enumerate() {
        let mut candidate = fixture_candidate();
        change(&mut candidate);
        persist(
            FORGED,
            &super::super::super::lineage::canonical_manifest(&candidate).expect("packed manifest"),
        );
        let expected = if index == 0 {
            Ok(FORGED.to_string())
        } else {
            absent()
        };
        let read = effect(&root, FORGED).map(|facts| facts.file_name);
        assert_eq!(read, expected, "manifest change {index}");
    }
    std::fs::remove_dir_all(root).expect("remove only test-owned private fixture");
}
