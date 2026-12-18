use std::fs;
use std::path::PathBuf;

use neural_stream_memory_ir_case_service::repository::{Repository, capability};

fn private_root() -> PathBuf {
    let random = capability().unwrap();
    std::env::temp_dir().join(format!(
        "neural-disjoint-authority-{}-{}",
        std::process::id(),
        blake3::hash(&random).to_hex()
    ))
}

#[test]
fn no_claimed_private_source_or_unregistered_case_store_enters_creator_registry() {
    let root = private_root();
    let mut repository = Repository::new(&root).unwrap();
    let before = repository.active_id().to_owned();
    for forged in [
        r#"{"seed":7,"name":"cooperative-2","format":"rwkv-clm-swarm-scenario","split":"train","tasks":[]}"#,
        r#"{"seed":7,"name":"cooperative-2","format":"rwkv-clm-swarm-scenario","privacy":"private","tasks":[]}"#,
        r#"{"seed":666,"name":"cooperative-2","format":"rwkv-clm-swarm-scenario","tasks":[]}"#,
    ] {
        assert!(repository.register_plan(forged, "").is_err());
        assert_eq!(repository.active_id(), before);
    }
    assert!(
        repository
            .append_run(
                "imported-case-store",
                blake3::hash(b"trace").to_hex().as_ref(),
                Vec::new()
            )
            .is_err()
    );
    assert_eq!(Repository::open(&root).unwrap().active_id(), before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn issuer_can_register_one_bounded_manifest_but_cannot_widen_it() {
    let root = private_root();
    let mut repository = Repository::new(&root).unwrap();
    let test_binary = std::env::current_exe().unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(file!());
    let registered = repository
        .register_generator(&test_binary, &source, 11, 20)
        .unwrap();
    assert_eq!(
        repository
            .register_generator(&test_binary, &source, 11, 20)
            .unwrap(),
        registered
    );
    assert_eq!(repository.active_id(), registered);
    assert!(
        repository
            .register_generator(&test_binary, &source, 11, 21)
            .is_err()
    );
    assert!(
        repository
            .register_generator(&test_binary, &source, 21, 20)
            .is_err()
    );
    assert!(
        repository
            .register_plan(
                r#"{"format":"rwkv-clm-swarm-scenario","seed":21,"split":"TRAIN","tasks":[]}"#,
                ""
            )
            .is_err()
    );
    assert_eq!(Repository::open(&root).unwrap().active_id(), registered);
    fs::remove_dir_all(root).unwrap();
}

/// The creator seed schedule and artifact-size bounds are inclusive at their
/// declared maximum and reject one more.
#[test]
fn declared_generator_bounds_are_inclusive_and_exclusive_by_one() {
    let root = private_root();
    let mut repository = Repository::new(&root).unwrap();
    let artifact = std::env::current_exe().unwrap();
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(file!());

    // Exactly the declared maximum seed span is a legal schedule.
    repository
        .register_generator(&artifact, &source, 0, 1_000_000)
        .unwrap();
    fs::remove_dir_all(&root).unwrap();

    let root = private_root();
    let mut repository = Repository::new(&root).unwrap();
    assert_eq!(
        repository
            .register_generator(&artifact, &source, 0, 1_000_001)
            .unwrap_err(),
        "invalid creator seed schedule"
    );
    fs::remove_dir_all(&root).unwrap();
}

/// An artifact one byte over the declared size is refused before it is hashed.
#[test]
fn oversized_generator_artifact_is_refused() {
    let root = private_root();
    let mut repository = Repository::new(&root).unwrap();
    let artifact = root.join("oversized-generator");
    let file = fs::File::create(&artifact).unwrap();
    file.set_len(128 * 1024 * 1024 + 1).unwrap();
    drop(file);
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(file!());
    assert_eq!(
        repository
            .register_generator(&artifact, &source, 1, 2)
            .unwrap_err(),
        "generator artifact/source must be a bounded regular file"
    );
    fs::remove_dir_all(root).unwrap();
}
