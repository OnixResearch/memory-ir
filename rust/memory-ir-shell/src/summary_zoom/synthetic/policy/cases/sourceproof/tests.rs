//! Model-free regressions for committed source input disjointness and custody.
use super::*;

fn cohort_manifests() -> ([Manifest; 4], Manifest) {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("checkout");
    let historical = historical::INPUTS.map(|source| {
        let bytes = git_output(
            checkout,
            &[
                "cat-file",
                "blob",
                &format!("{}:{}", source.commit, source.cohort),
            ],
        )
        .expect("historical committed cohort");
        assert_eq!(bytes.len(), source.length_bytes);
        assert!(digest_matches(&bytes, source.sha256));
        let manifest: Manifest =
            serde_json::from_slice(&bytes).expect("historical cohort manifest");
        expansion::validate_manifest(&manifest).expect("historical manifest");
        manifest
    });
    let prospective_bytes = std::fs::read(
        checkout.join("research/current/epoch_bound_summary_zoom_prospective_d/COHORT.json"),
    )
    .expect("prospective cohort");
    assert!(digest_matches(&prospective_bytes, INPUT_SHA256));
    let new: Manifest = serde_json::from_slice(&prospective_bytes).expect("new cohort manifest");
    expansion::validate_manifest(&new).expect("new manifest");
    (historical, new)
}

#[test]
fn committed_source_binding_covers_roster_and_zero_overlap() {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("checkout");
    let bytes = expected_receipt_bytes(checkout).expect("committed model-free certificate");
    let certificate: serde_json::Value =
        serde_json::from_slice(&bytes).expect("canonical certificate");
    let revision = git_output(checkout, &["rev-parse", "--verify", "HEAD"])
        .expect("committed source revision");
    let revision = std::str::from_utf8(&revision)
        .expect("revision ASCII")
        .trim();
    assert_eq!(certificate["schema"], SCHEMA);
    assert_eq!(certificate["prospective_commit"], revision);
    assert_eq!(certificate["prospective_cohort_sha256"], INPUT_SHA256);
    assert_eq!(certificate["prospective_protocol_sha256"], PROTOCOL_SHA256);
    assert_eq!(
        certificate["prospective_manifest_sha256"],
        ACTIVE_MANIFEST_SHA256
    );
    assert_eq!(
        certificate["counts"],
        serde_json::json!({
            "families_per_cohort": 9,
            "subject_fields_per_cohort": 9,
            "source_bytes_per_cohort": 72,
            "questions_per_cohort": 54,
            "memory_off_prompts_per_cohort": 54
        })
    );
    let histories = certificate["historical_sources"]
        .as_array()
        .expect("four independently bound histories");
    assert_eq!(histories.len(), 4);
    for (bound, source) in histories.iter().zip(historical::INPUTS) {
        assert_eq!(bound["source_commit"], source.commit);
        assert_eq!(bound["source_tree_oid"], source.tree);
        assert_eq!(bound["cohort_git_blob_oid"], source.blob);
        assert_eq!(bound["cohort_sha256"], source.sha256);
        assert_eq!(
            bound["overlaps"],
            serde_json::json!({
            "family_ids": 0,
            "subject_fields": 0,
            "source_bytes": 0,
            "questions": 0,
            "memory_off_prompts": 0
            })
        );
    }
}

#[test]
fn every_input_identity_collision_blocks_issuance() {
    let (historical_manifests, new_manifest) = cohort_manifests();
    for historical in &historical_manifests {
        let old = Identity::from_manifest(historical).expect("historical identity");
        let mut new = Identity::from_manifest(&new_manifest).expect("prospective identity");
        new.family_ids.insert(*old.family_ids.first().unwrap());
        assert!(no_overlap(&old, &new).is_err(), "historical family reused");
        new.family_ids.remove(old.family_ids.first().unwrap());

        new.subject_fields
            .insert(*old.subject_fields.first().unwrap());
        assert!(
            no_overlap(&old, &new).is_err(),
            "historical subject/field reused"
        );
        new.subject_fields
            .remove(old.subject_fields.first().unwrap());

        new.source_bytes.insert(*old.source_bytes.first().unwrap());
        assert!(
            no_overlap(&old, &new).is_err(),
            "historical source payload reused"
        );
        new.source_bytes.remove(old.source_bytes.first().unwrap());

        new.questions.insert(old.questions.first().unwrap().clone());
        assert!(
            no_overlap(&old, &new).is_err(),
            "historical question reused"
        );
        new.questions.remove(old.questions.first().unwrap());

        new.memory_off_prompts
            .insert(old.memory_off_prompts.first().unwrap().clone());
        assert!(
            no_overlap(&old, &new).is_err(),
            "historical framed prompt reused"
        );
    }
}

#[test]
fn alternate_private_parent_cannot_issue_receipt() {
    use std::os::unix::fs::DirBuilderExt;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let scratch = std::env::temp_dir().join(format!(
        "summary-zoom-source-proof-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let parent = scratch.join(CAMPAIGN_ID);
    std::fs::create_dir(&scratch).expect("isolated scratch");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&parent)
        .expect("private campaign parent");
    assert!(
        source_certificate(&parent, true).is_err(),
        "same basename outside canonical scratch parent must fail"
    );
    assert!(!parent.join(CERTIFICATE_NAME).exists());
    std::fs::remove_dir(parent).expect("remove private parent");
    std::fs::remove_dir(scratch).expect("remove scratch");
}

#[test]
fn private_receipt_rejects_world_readability_and_symlinks() {
    use std::os::unix::fs::PermissionsExt;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let scratch = std::env::temp_dir().join(format!(
        "summary-zoom-source-receipt-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir(&scratch).expect("receipt scratch");
    let receipt = scratch.join("receipt.json");
    std::fs::write(&receipt, b"private bytes").expect("receipt");
    std::fs::set_permissions(&receipt, std::fs::Permissions::from_mode(0o600))
        .expect("private receipt mode");
    assert_eq!(
        custody::read_receipt(&receipt).expect("private receipt"),
        b"private bytes"
    );
    std::fs::set_permissions(&receipt, std::fs::Permissions::from_mode(0o644))
        .expect("weaken receipt mode");
    assert!(
        custody::read_receipt(&receipt).is_err(),
        "world-readable receipt denied"
    );
    let link = scratch.join("link.json");
    std::os::unix::fs::symlink(&receipt, &link).expect("symlink fixture");
    assert!(
        custody::read_receipt(&link).is_err(),
        "receipt symlink denied"
    );
    std::fs::remove_file(link).expect("remove link");
    std::fs::remove_file(receipt).expect("remove receipt");
    std::fs::remove_dir(scratch).expect("remove scratch");
}
