mod checkout;

use super::*;

#[test]
fn rejects_alternate_private_roots_before_receipt_access() {
    let parent = std::path::Path::new("/owner/campaign");
    let expected_final = parent.join("partition-final");
    let expected_witness = parent.join("selection-witness/selection-witness.json");
    fixed_final_paths(parent, &expected_final, &expected_witness).expect("exact fixed layout");
    assert!(
        fixed_final_paths(
            parent,
            std::path::Path::new("/tmp/other-final"),
            &expected_witness
        )
        .is_err()
    );
    assert!(
        fixed_final_paths(
            parent,
            &expected_final,
            std::path::Path::new("/tmp/other-witness")
        )
        .is_err()
    );
}

fn sample_manifest(
    entries: Vec<super::super::opening::Entry>,
    charged_tokens: u64,
    wall_ns: u128,
) -> Manifest {
    let ordered_entries_blake3 =
        super::super::opening::ordered_tree(&entries).expect("fixture ordered tree");
    Manifest {
        schema: "neural-stream.summary-zoom-final-handoff.v1",
        selected_source_commit: "a".repeat(40),
        selected_source_tree_oid: "b".repeat(40),
        cohort_sha256: "c".repeat(64),
        protocol_sha256: "d".repeat(64),
        source_certificate_blake3: "9".repeat(64),
        source_build_manifest_sha256: "a".repeat(64),
        reviewer_role: "independent-readonly-reviewer".to_string(),
        reviewer_identity: "actual-reviewer-session".to_string(),
        selection_witness_sha256: "e".repeat(64),
        final_report_sha256: "f".repeat(64),
        arm_ledger_name: "campaign-final-arm-events.jsonl",
        arm_ledger_sha256: "1".repeat(64),
        arm_ledger_bytes_len: 1,
        arm_ledger_blake3: "2".repeat(64),
        arm_ledger_events: 216,
        partition_deadline_boottime_ns: u128::MAX,
        campaign_deadline_boottime_ns: u128::MAX,
        gguf_sha256: super::super::super::model::REVISION_HEX,
        ollama_executable_sha256: super::super::super::model::EXECUTABLE_HEX,
        ollama_import_manifest_sha256: super::super::super::model::MANIFEST_HEX,
        observed_wall_unix_ns: 1_000,
        final_rows: 108,
        final_charged_tokens: charged_tokens,
        campaign_charged_tokens: charged_tokens,
        final_arm_wall_ns: wall_ns,
        campaign_arm_wall_ns: wall_ns,
        campaign_startup_ns: 10,
        ordered_entries_blake3,
        entries,
    }
}

#[test]
fn changed_witness_and_public_redaction_are_detected_without_opening_labels() {
    let fixture = super::super::tests::Fixture::new(true);
    let arm = std::fs::File::open(fixture.root.join("case-fixture-0-0-s11-memory_off"))
        .expect("first private arm");
    let effect = "active";
    super::super::super::audit::write_private(&arm, effect, b"owner-only effect")
        .expect("persist first proof-bearing effect");
    let (entries, tokens, wall) = fixture.read().expect("complete private observations");
    let manifest = sample_manifest(entries, tokens, wall);
    let private = serde_json::to_vec(&manifest).expect("private JSON");
    assert_redacted_public_manifest(&manifest, &private, effect);
    let dir = std::fs::File::open(&fixture.root).expect("private root descriptor");
    super::super::super::audit::write_private(&dir, "selection-witness.json", b"initial-witness")
        .expect("initial witness bytes");
    assert!(
        super::super::checks::unchanged_private(
            &fixture.root,
            "selection-witness.json",
            b"initial-witness"
        )
        .is_ok()
    );
    std::fs::remove_file(fixture.root.join("selection-witness.json"))
        .expect("remove only fixture witness");
    super::super::super::audit::write_private(&dir, "selection-witness.json", b"altered-witness")
        .expect("changed witness bytes");
    assert!(
        super::super::checks::unchanged_private(
            &fixture.root,
            "selection-witness.json",
            b"initial-witness"
        )
        .is_err()
    );
}

fn assert_redacted_public_manifest(manifest: &Manifest, private: &[u8], effect: &str) {
    let public = super::public::projection(manifest, blake3::hash(private).to_hex().to_string());
    let public_json = serde_json::to_value(&public).expect("public JSON");
    let fields = public_json.as_object().expect("public projection keys");
    let expected = [
        "schema",
        "selected_source_commit",
        "selected_source_tree_oid",
        "cohort_sha256",
        "protocol_sha256",
        "source_build_manifest_sha256",
        "selection_witness_sha256",
        "final_report_sha256",
        "private_manifest_blake3",
        "final_rows",
        "final_charged_tokens",
        "campaign_charged_tokens",
        "final_arm_wall_ns",
        "campaign_arm_wall_ns",
        "campaign_startup_ns",
        "non_claims",
    ];
    assert_eq!(fields.len(), expected.len());
    assert!(expected.iter().all(|field| fields.contains_key(*field)));
    let bytes = serde_json::to_string(&public_json).expect("public bytes");
    assert!(!bytes.contains("fixture-0-0"));
    assert!(!bytes.contains(&manifest.entries[0].row_sha256));
    assert!(!bytes.contains(&manifest.entries[0].call_receipt_sha256[0]));
    let effect_index = manifest.entries[0]
        .effect_names
        .iter()
        .position(|name| name == effect)
        .expect("private effect listed");
    assert!(!bytes.contains(&manifest.entries[0].effect_sha256[effect_index]));
    assert!(!bytes.contains(effect));
    assert!(!bytes.contains("source_ids"));
    assert!(!bytes.contains("response_hex"));
    assert!(!bytes.contains("actual-reviewer-session"));
    assert_eq!(
        public_json["private_manifest_blake3"],
        blake3::hash(private).to_hex().as_str()
    );
    assert_eq!(
        public_json["source_build_manifest_sha256"],
        manifest.source_build_manifest_sha256
    );
}

#[test]
fn final_seal_cannot_be_duplicated_or_public_receipt_restamped() {
    let fixture = super::super::tests::Fixture::new(false);
    let (entries, tokens, wall) = fixture.read().expect("108 private rows read before write");
    let manifest = sample_manifest(entries, tokens, wall);
    let private = serde_json::to_vec(&manifest).expect("private JSON");
    let public = serde_json::to_vec(&super::public::projection(
        &manifest,
        blake3::hash(&private).to_hex().to_string(),
    ))
    .expect("aggregate receipt");
    let directory = std::fs::File::open(&fixture.root).expect("private directory");
    super::super::super::audit::write_private(&directory, PRIVATE_FILE, &private)
        .expect("first immutable seal");
    assert!(super::super::super::audit::write_private(&directory, PRIVATE_FILE, &private).is_err());
    let public_root = fixture.root.join(PUBLIC_DIRECTORY);
    publish_public(&public_root, &public).expect("first fresh public directory");
    assert_eq!(
        std::fs::read(public_root.join(PUBLIC_FILE)).expect("public readback"),
        public
    );
    assert!(
        publish_public(&public_root, &public).is_err(),
        "public receipt cannot be restamped"
    );
}

#[test]
fn oversized_effect_inventory_cannot_bypass_private_seal_limit() {
    let fixture = super::super::tests::Fixture::new(false);
    let (mut entries, tokens, wall) = fixture.read().expect("108 private rows");
    for entry in &mut entries {
        for index in 1..=200 {
            entry.effect_names.push(format!("audit-{index}"));
            entry.effect_sha256.push("a".repeat(64));
            entry.effect_bytes_len.push(128);
        }
    }
    let private = serde_json::to_vec(&sample_manifest(entries, tokens, wall))
        .expect("bounded complete effect inventory");
    assert!(
        private.len() > 1_048_576,
        "source-bound effect names, digests and lengths exceed the private receipt bound"
    );
    let directory = std::fs::File::open(&fixture.root).expect("owner-private root");
    assert!(
        super::super::super::audit::write_private(&directory, PRIVATE_FILE, &private).is_err(),
        "oversized handoff must fail rather than bypass the private byte cap"
    );
    assert!(!fixture.root.join(PRIVATE_FILE).exists());
}
