use super::*;

#[path = "tests/control.rs"]
mod control;

#[test]
fn reviewed_supervisor_requires_exact_pinned_bytes_before_attestation() {
    use std::io::Write;

    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("checkout");
    let source = checkout.join("tools/supervise_summary_zoom_campaign.py");
    verify_committed_supervisor_bytes(checkout, &source).expect("committed supervisor source");
    if checkout == Path::new(crate::summary_zoom::synthetic::SOURCE_GATE) {
        assert_eq!(
            reviewed_supervisor(checkout).expect("exact-H source gate supervisor"),
            source
        );
    } else {
        // The owner checkout is not the detached reviewer gate.
        assert!(reviewed_supervisor(checkout).is_err());
    }
    // Under the test home, not the system temporary directory: the reviewed
    // source must sit on an owner-only parent chain, which /tmp is not.
    let root = std::path::PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-reviewed-source-{}-{}",
            std::process::id(),
            super::super::clock::wall_unix_ns().expect("test clock"),
        ));
    let tools = root.join("tools");
    std::fs::create_dir_all(&root).expect("owned fixture");
    std::fs::create_dir(&tools).expect("owned tools fixture");
    let copy = tools.join("supervise_summary_zoom_campaign.py");
    assert_eq!(
        std::fs::copy(&source, &copy).expect("supervisor bytes"),
        std::fs::metadata(&source)
            .expect("supervisor metadata")
            .len()
    );
    assert!(reviewed_supervisor(&root).is_err());
    verify_committed_supervisor_bytes(checkout, &copy).expect("matching committed Git bytes");
    // A group- or world-writable supervisor can be edited between the read and
    // the exec, so the mode is part of the reviewed bytes.
    std::fs::set_permissions(&copy, std::os::unix::fs::PermissionsExt::from_mode(0o666))
        .expect("fixture mode");
    assert_eq!(
        verify_committed_supervisor_bytes(checkout, &copy),
        Err("reviewed supervisor source is group or world writable".to_string())
    );
    std::fs::set_permissions(&copy, std::os::unix::fs::PermissionsExt::from_mode(0o644))
        .expect("fixture mode");
    std::fs::OpenOptions::new()
        .write(true)
        .open(&copy)
        .expect("fixture copy")
        .write_all(b"!")
        .expect("mutate only fixture byte");
    assert!(verify_committed_supervisor_bytes(checkout, &copy).is_err());
    std::fs::remove_dir_all(root).expect("remove only owned fixture");
}

#[test]
fn development_stale_baselines_read_e1_not_the_historical_e0_pair() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let cases = super::super::cases::load(
        &fixture.join("COHORT.json"),
        &fixture.join("PREREGISTRATION_V2.md"),
        Partition::Development,
    )
    .expect("frozen development inputs");
    let case = cases
        .iter()
        .find(|case| case.control.as_deref() == Some("stale_lineage"))
        .expect("development stale control");
    assert_eq!(initial_epoch_for(case, "memory_off"), "E1");
    assert_eq!(initial_epoch_for(case, "raw_source"), "E1");
    assert_eq!(initial_epoch_for(case, "hierarchical_read"), "E0");
    let e1_config = super::super::authority::config(case, initial_epoch_for(case, "raw_source"))
        .expect("E1 baseline grant");
    let e0_config =
        super::super::authority::config(case, initial_epoch_for(case, "hierarchical_read"))
            .expect("E0 staged grant");
    assert!(!e1_config.temporal_control);
    assert!(Repository::temporal_capable(&e0_config));
    let e1_sources = source_roster(case, &e1_config).expect("complete E1 roster");
    let e0_sources = source_roster(case, &e0_config).expect("initial E0 roster");
    assert_eq!(e1_sources.len(), 8);
    assert_eq!(e0_sources.len(), 4);

    compare_persisted_snapshots(case, e1_config, e0_config, e1_sources, e0_sources);
}

fn compare_persisted_snapshots(
    case: &Case,
    e1_config: super::super::host::Config,
    e0_config: super::super::host::Config,
    e1_sources: Vec<super::super::host::Source>,
    e0_sources: Vec<super::super::host::Source>,
) {
    let root = std::env::temp_dir().join(format!(
        "summary-zoom-dev-{}-{}",
        std::process::id(),
        super::super::clock::wall_unix_ns().expect("fresh test wall clock"),
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated test parent");
    {
        let e1 = super::super::authority::source_epoch(case, "E1");
        let successor =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[4].id)
                .expect("frozen E1 successor");
        let predecessor =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[2].id)
                .expect("frozen E0 predecessor");
        let mut e1_host = Repository::new(
            root.join("e1"),
            e1_config.clone(),
            e1_sources,
            Some((successor, predecessor)),
        )
        .expect("actual persisted E1 snapshot");
        assert_eq!(e1_host.initial_snapshot(), Some((e1, 14, 8)));
        let e1_context = super::super::tree::authorized_context(&mut e1_host, case, &e1_config, e1)
            .expect("full E1 authorized raw context");

        let e0 = super::super::authority::source_epoch(case, "E0");
        let mut e0_host = Repository::new(root.join("e0"), e0_config.clone(), e0_sources, None)
            .expect("actual persisted E0 snapshot");
        assert_eq!(e0_host.initial_snapshot(), Some((e0, 5, 4)));
        let early = case.stale_at_e0().expect("frozen stale E0 control");
        let e0_context =
            super::super::tree::authorized_context(&mut e0_host, &early, &e0_config, e0)
                .expect("historical E0 authorized raw context");

        let final_line =
            super::super::prompt::raw_line(&case.sources[7]).expect("frozen E1 final line");
        assert!(e1_context.ends_with(&final_line));
        assert!(
            !e0_context
                .windows(final_line.len())
                .any(|window| window == final_line)
        );
        assert_eq!(e1_context.iter().filter(|&&byte| byte == b'\n').count(), 8);
        assert_eq!(e0_context.iter().filter(|&&byte| byte == b'\n').count(), 4);
    }
    std::fs::remove_dir_all(root).expect("remove only this test's private root");
}

#[test]
fn supervised_layout_rejects_redirected_and_symlinked_partition_roots() {
    // Check subpath isolation in an owned fixture; the entrypoint separately
    // requires the unique canonical scratch parent before any model import.
    let parent = PathBuf::from(std::env::var_os("HOME").expect("test home"))
        .join(".cache")
        .join(format!(
            "summary-zoom-layout-{}-{}",
            std::process::id(),
            super::super::clock::wall_unix_ns().expect("test wall clock"),
        ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&parent)
        .expect("isolated layout parent");
    let model_store = parent.join("model-store");
    let redirected = parent.join("redirected-development");
    for directory in [&model_store, &redirected] {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(directory)
            .expect("isolated private fixture");
    }
    let mut options = Options {
        cohort: PathBuf::new(),
        protocol: PathBuf::new(),
        campaign_parent: parent.clone(),
        private_root: redirected.clone(),
        model_store: model_store.clone(),
        python: PathBuf::new(),
        sidecar: PathBuf::new(),
        partition: Partition::Development,
        final_witness: None,
        development_root: None,
    };
    assert!(validate_partition_paths(&options).is_err());
    options.private_root = parent.join("partition-development");
    std::os::unix::fs::symlink(&redirected, &options.private_root)
        .expect("isolated private symlink fixture");
    assert!(validate_partition_paths(&options).is_err());
    assert!(
        std::fs::read_dir(&model_store)
            .expect("untouched store")
            .next()
            .is_none()
    );
    std::fs::remove_dir_all(&parent).expect("remove only private layout fixture");
}
