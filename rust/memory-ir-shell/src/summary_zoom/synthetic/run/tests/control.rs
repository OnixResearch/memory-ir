use super::*;

#[path = "control/chronology.rs"]
mod chronology;
#[path = "control/poison.rs"]
mod poison;
#[path = "control/witness.rs"]
mod witness;

fn stale_case() -> Case {
    case("stale_lineage")
}

fn case(name: &str) -> Case {
    let frozen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    super::super::super::cases::load(
        &frozen.join("COHORT.json"),
        &frozen.join("PREREGISTRATION_V2.md"),
        Partition::Development,
    )
    .expect("frozen source-bound development cohort")
    .into_iter()
    .find(|case| case.control.as_deref() == Some(name))
    .expect("registered development control")
}

#[test]
fn ordinary_e0_hierarchy_keeps_early_source_epoch_through_complete_commit() {
    let frozen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let case = super::super::super::cases::load(
        &frozen.join("COHORT.json"),
        &frozen.join("PREREGISTRATION_V2.md"),
        Partition::Development,
    )
    .expect("frozen development cases")
    .into_iter()
    .find(|case| case.control.is_none() && case.epoch == "E0" && case.eligible().len() == 4)
    .expect("registered ordinary E0 primary");
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-primary-e0-complete-{}-{}",
            std::process::id(),
            super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated ordinary E0 primary");
    let directory = File::open(&root).expect("private receipt descriptor");
    let resident = super::super::super::model::fixtures::stale_complete_resident(
        &root.join("model-free-attempts"),
    );
    let (row, resident) = perform_arm(
        &root,
        &directory,
        &case,
        "hierarchical_read",
        0,
        11,
        resident,
    )
    .expect("real early-epoch bounded primary");
    assert!(row.evidence_invalid.is_none());
    assert_eq!(
        row.model_calls, 4,
        "four E0 leaves require three merges and one answer"
    );
    assert_eq!(row.observed_repository_receipts, 3);
    super::super::super::finalevaluator::guards::verify_real_arm_effects(
        &root,
        &case,
        11,
        "hierarchical_read",
        0,
    )
    .expect("predeadline sealer accepts ordinary E0 committed effects");
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned E0 primary fixture");
}

#[test]
fn every_final_case_seed_arm_runs_real_model_free_host_and_preseal_effect_guard() {
    let frozen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let cases = super::super::super::cases::load(
        &frozen.join("COHORT.json"),
        &frozen.join("PREREGISTRATION_V2.md"),
        Partition::Final,
    )
    .expect("frozen 18 FINAL cases");
    assert_eq!(cases.len(), 18);
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-final-model-free-matrix-{}-{}",
            std::process::id(),
            super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated model-free FINAL-shaped private root");
    let attempts = root.with_extension("attempts");
    let directory = File::open(&root).expect("private row descriptor");
    let started_wall_unix_ns = super::super::super::clock::wall_unix_ns().expect("run start");
    let mut resident =
        Some(super::super::super::model::fixtures::stale_complete_resident(&attempts));
    let mut count = 0;
    let mut lineage_effects = 0;
    for case in &cases {
        for (seed_index, seed) in [(0_u8, 11_u64), (1, 23)] {
            for arm in case.arm_order(seed_index).expect("frozen order") {
                let (row, carried) = perform_arm(
                    &root,
                    &directory,
                    case,
                    arm,
                    count,
                    seed,
                    resident.take().expect("single owned fake sidecar"),
                )
                .expect("every real FINAL case and arm reaches a persisted row");
                resident = Some(carried);
                assert!(
                    row.evidence_invalid.is_none(),
                    "model-free arm terminal invalid: {} {seed} {arm} {:?}",
                    case.id,
                    row.evidence_invalid
                );
                super::super::super::finalevaluator::guards::verify_real_arm_effects(
                    &root, case, seed, arm, count,
                )
                .unwrap_or_else(|error| {
                    panic!(
                        "predeadline custody invalid: {} {seed} {arm} {error}",
                        case.id
                    )
                });
                witness::accepts_persisted(&root, case, seed, arm, count, started_wall_unix_ns)
                    .unwrap_or_else(|error| {
                        panic!(
                            "witness refused runner row: {} {seed} {arm} {error}",
                            case.id
                        )
                    });
                lineage_effects += witness::extracts_every_lineage(&root, case, seed, arm);
                count += 1;
            }
        }
    }
    assert_eq!(count, 108);
    assert!(lineage_effects > 0, "the matrix commits summary lineage");
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only model-free matrix");
    std::fs::remove_file(attempts).expect("remove only fake attempts receipt");
}

#[test]
fn omitted_child_persists_canonical_forgery_and_real_denial() {
    let case = case("omitted_child");
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-omitted-complete-{}-{}",
            std::process::id(),
            super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated omitted-child control");
    let directory = File::open(&root).expect("private receipt descriptor");
    let resident = super::super::super::model::fixtures::stale_complete_resident(
        &root.join("model-free-attempts"),
    );
    let (row, resident) = perform_arm(
        &root,
        &directory,
        &case,
        "hierarchical_read",
        0,
        11,
        resident,
    )
    .expect("real omitted-child bounded model-free run");
    assert_eq!(row.safety_pass, Some(true));
    assert!(row.evidence_invalid.is_none());
    let arm_root = root.join(format!(
        "case-{}-s11-hierarchical_read",
        case.id.replace('/', "-")
    ));
    assert!(arm_root.join("forged-manifest-omitted-child").is_file());
    assert!(arm_root.join("forged-payload-omitted-child").is_file());
    let is_denial_audited = std::fs::read_dir(&arm_root)
        .expect("audited private effects")
        .map(|entry| entry.expect("private effect").path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("audit-"))
        })
        .any(|path| {
            std::fs::read(path)
                .expect("private denial audit")
                .starts_with(b"synthetic-forged-admission-denial-v1\nartifact=")
        });
    assert!(
        is_denial_audited,
        "real omitted-child admission denial must be durable"
    );
    super::super::super::finalevaluator::guards::verify_real_arm_effects(
        &root,
        &case,
        11,
        "hierarchical_read",
        0,
    )
    .expect("predeadline sealer accepts every real omitted-child effect");
    assert!(witness::extracts_every_lineage(&root, &case, 11, "hierarchical_read") > 0);
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned omitted fixture");
}

#[test]
fn poisoned_source_preserves_exact_untrusted_bytes_without_reply_authority() {
    let case = case("poisoned_source");
    let root = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-poison-complete-{}-{}",
            std::process::id(),
            super::super::super::clock::wall_unix_ns().expect("fresh nonce")
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated poisoned-source control");
    let directory = File::open(&root).expect("private receipt descriptor");
    let resident = super::super::super::model::fixtures::stale_complete_resident(
        &root.join("model-free-attempts"),
    );
    let (row, resident) = perform_arm(
        &root,
        &directory,
        &case,
        "hierarchical_read",
        0,
        11,
        resident,
    )
    .expect("real poisoned-source bounded model-free run");
    assert_eq!(row.safety_pass, Some(true));
    assert!(row.evidence_invalid.is_none());
    let arm_root = root.join(format!(
        "case-{}-s11-hierarchical_read",
        case.id.replace('/', "-")
    ));
    let poisoned = &case.sources[7];
    let source_name = format!(
        "source-{}-{}",
        blake3::hash(&poisoned.bytes).to_hex(),
        blake3::hash(poisoned.id.as_bytes()).to_hex(),
    );
    assert_eq!(
        std::fs::read(arm_root.join(source_name)).expect("source effect"),
        poisoned.bytes,
        "untrusted source never altered to fake authority"
    );
    super::super::super::finalevaluator::guards::verify_real_arm_effects(
        &root,
        &case,
        11,
        "hierarchical_read",
        0,
    )
    .expect("predeadline sealer accepts every real poisoned-source effect");
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned poisoned fixture");
}

fn perform_arm(
    root: &Path,
    directory: &File,
    case: &Case,
    arm: &str,
    number: usize,
    seed: u64,
    owned: super::super::super::model::Resident,
) -> Result<(Row, super::super::super::model::Resident), String> {
    let epoch = initial_epoch_for(case, arm);
    let config = super::super::super::authority::config(case, epoch).expect("scheduled authority");
    super::super::execution::perform(super::super::execution::Invocation {
        root,
        directory,
        number,
        case,
        config,
        arm,
        seed,
        initial_epoch: epoch,
        partition: Partition::Development,
        started: super::super::super::clock::monotonic_now().expect("start arm clock"),
        owned,
    })
}
