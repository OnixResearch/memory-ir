use super::*;

#[test]
fn evidence_only_commit_advances_evidence_head_but_never_pinned_run_head() {
    let fixture = super::super::super::tests::Fixture::new(false);
    let (entries, tokens, wall) = fixture.read().expect("complete private fixture");
    let (run, evidence, frozen) = detached_fixture_checkouts(&fixture);
    let public_root = evidence.join("research/current").join(PUBLIC_DIRECTORY);
    assert_eq!(
        validate_public_destination(&public_root, &frozen)
            .expect("separate fresh evidence checkout"),
        evidence
    );
    let mut manifest = sample_manifest(entries, tokens, wall);
    manifest.selected_source_commit = frozen.clone();
    manifest.selected_source_tree_oid = git_revision(&run, "HEAD^{tree}").expect("frozen tree");
    let private = serde_json::to_vec(&manifest).expect("private JSON");
    let public = serde_json::to_vec(&super::super::public::projection(
        &manifest,
        blake3::hash(&private).to_hex().to_string(),
    ))
    .expect("public JSON");
    publish_public(&public_root, &public).expect("safe aggregate only");
    commit_aggregate_receipt(&evidence);
    assert_ne!(
        git_revision(&evidence, "HEAD").expect("evidence commit"),
        frozen
    );
    assert_eq!(
        git_revision(&run, "HEAD").expect("pinned run checkout"),
        frozen
    );
    assert_eq!(
        git_revision(&run, "HEAD^{tree}").expect("pinned run tree"),
        manifest.selected_source_tree_oid
    );
    let persisted: serde_json::Value = serde_json::from_slice(
        &std::fs::read(public_root.join(PUBLIC_FILE)).expect("committed aggregate"),
    )
    .expect("aggregate JSON");
    assert_eq!(persisted["selected_source_commit"], frozen);
    assert_eq!(
        persisted["private_manifest_blake3"],
        blake3::hash(&private).to_hex().as_str()
    );
    assert!(
        validate_public_destination(&public_root, &frozen).is_err(),
        "committed receipt never restamps"
    );
    super::super::super::tests::local_git(
        &run,
        &[
            "worktree",
            "remove",
            evidence.to_str().expect("fixture path"),
        ],
    );
}

fn detached_fixture_checkouts(
    fixture: &super::super::super::tests::Fixture,
) -> (std::path::PathBuf, std::path::PathBuf, String) {
    let run = fixture.root.join("run-checkout");
    let evidence = fixture.root.join("evidence-checkout");
    std::fs::create_dir(&run).expect("test checkout");
    super::super::super::tests::local_git(&run, &["init", "--quiet"]);
    let current = run.join("research/current");
    std::fs::create_dir_all(&current).expect("test current directory");
    std::fs::write(current.join("source.txt"), b"frozen run checkout\n").expect("test source");
    super::super::super::tests::local_git(&run, &["add", "research/current/source.txt"]);
    super::super::super::tests::local_git(
        &run,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "freeze fixture",
        ],
    );
    let frozen = git_revision(&run, "HEAD").expect("frozen source OID");
    assert!(
        ensure_detached_checkout(&run).is_err(),
        "a mutable branch is not a model-run checkout"
    );
    super::super::super::tests::local_git(&run, &["switch", "--quiet", "--detach", "HEAD"]);
    ensure_detached_checkout(&run).expect("immutable detached model-run checkout");
    super::super::super::tests::local_git(
        &run,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            evidence.to_str().expect("fixture path"),
        ],
    );
    (run, evidence, frozen)
}

fn commit_aggregate_receipt(evidence: &std::path::Path) {
    super::super::super::tests::local_git(
        evidence,
        &[
            "add",
            "research/current/epoch_bound_summary_zoom_prospective_d_evidence/HANDOFF_RECEIPT.json",
        ],
    );
    super::super::super::tests::local_git(
        evidence,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "evidence only",
        ],
    );
}
