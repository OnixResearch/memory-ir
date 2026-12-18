#[test]
fn path_and_record_bounds_reject_before_execution() -> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-path-bounds")?;
    let case = super::native_fixture::case()?;
    for path in [
        "relative".to_owned(),
        "/bad\0path".to_owned(),
        format!("/{}", "x".repeat(4096)),
    ] {
        let mut config = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
        config.home = std::path::PathBuf::from(path);
        let selection = super::host_fixture::selection(&case, &["true"])?;
        assert!(matches!(neural_stream_memory_ir_shell::materialization::training::native::Context::new(config, selection, case.scope), Err(neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration)));
    }
    let mut config = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    config.executable_search_path = vec![std::path::PathBuf::from("/x"); 65];
    let selection = super::host_fixture::selection(&case, &["true"])?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            config,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );
    let mut config = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    config.executable_search_path =
        vec![std::path::PathBuf::from(format!("/{}", "x".repeat(4000))); 20];
    let selection = super::host_fixture::selection(&case, &["true"])?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            config, selection, case.scope
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );
    files.finish()
}

#[test]
fn descriptor_binds_configuration_but_is_not_a_fresh_invocation_id()
-> super::native_fixture::TestResult {
    let files = super::disk_fixture::Files::new("owned-descriptor")?;
    let case = super::native_fixture::case()?;
    let original = super::host_fixture::context(&case, &files.path, &["true"], 1000, 64)?;
    let changed = super::host_fixture::context(&case, &files.path, &["true"], 999, 64)?;
    assert_ne!(original.target().descriptor, changed.target().descriptor);
    let value: serde_json::Value =
        serde_json::from_slice(original.record()).map_err(|error| error.to_string())?;
    assert_eq!(
        value["host_revision"],
        "eff17736a6330cfe8f5d8fec2d986b65ff885f8d"
    );
    let config = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    let selection = super::host_fixture::selection(&case, &["true"])?;
    let mut scope = case.scope;
    scope.invocation = super::training_fixtures::id(99);
    let next = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        config, selection, scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(next.target().descriptor, original.target().descriptor);
    assert_ne!(next.target(), original.target());
    files.finish()
}

fn context_with_selection(
    case: &super::native_fixture::Case,
    root: &std::path::Path,
    check_id: &str,
    argv: &[String],
    check_count: usize,
    local_process_available: bool,
) -> super::native_fixture::TestResult<
    Result<
        neural_stream_memory_ir_shell::materialization::training::native::Context,
        neural_stream_memory_ir_shell::materialization::training::native::Failure,
    >,
> {
    let argv_refs = argv.iter().map(String::as_str).collect::<Vec<_>>();
    let mut configuration = super::host_fixture::configuration(root, &argv_refs, 1000, 64);
    configuration.allowed_checks[0].check_id = check_id.to_owned();
    let selection = super::host_fixture::selection_with(
        &case.plan,
        check_id,
        argv,
        check_count,
        local_process_available,
    )
    .map_err(|error| format!("{error:?}"))?;
    Ok(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        ),
    )
}

#[test]
fn invocation_requires_one_selected_unblocked_check_and_configuration()
-> super::native_fixture::TestResult {
    // Pins each independent selected-check shape rejection.
    let files = super::disk_fixture::Files::new("owned-selected-shape")?;
    let case = super::native_fixture::case()?;
    let argv = vec!["true".to_owned()];

    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    configuration
        .allowed_checks
        .push(configuration.allowed_checks[0].clone());
    let selection = super::host_fixture::selection(&case, &["true"])?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );

    let selection = super::host_fixture::selection_with(&case.plan, "fixture", &argv, 2, true)?;
    assert_eq!(selection.required_checks().len(), 2);
    assert!(selection.blockers().is_empty());
    let configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );

    let selection = super::host_fixture::selection_with(&case.plan, "fixture", &argv, 1, false)?;
    assert_eq!(selection.required_checks().len(), 1);
    assert!(!selection.blockers().is_empty());
    let configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );
    files.finish()
}

#[test]
fn invocation_fields_accept_their_inclusive_maxima() -> super::native_fixture::TestResult {
    // Pins the inclusive 4096-byte path, 128-byte identifier and 64-entry
    // search-path maxima.
    let files = super::disk_fixture::Files::new("owned-inclusive-bounds")?;
    let case = super::native_fixture::case()?;

    let selection = super::host_fixture::selection(&case, &["true"])?;
    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    let path = format!("/{}", "p".repeat(4095));
    configuration.home = std::path::PathBuf::from(&path);
    let context = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration,
        selection,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    let record: serde_json::Value =
        serde_json::from_slice(context.record()).map_err(|error| error.to_string())?;
    assert_eq!(record["home"], path);

    let id = "c".repeat(128);
    let context = context_with_selection(&case, &files.path, &id, &["true".to_owned()], 1, true)?
        .map_err(|error| format!("{error:?}"))?;
    assert!(!context.record().is_empty());

    let selection = super::host_fixture::selection(&case, &["true"])?;
    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    configuration.executable_search_path = vec![std::path::PathBuf::from("/x"); 64];
    let context = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration,
        selection,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert!(!context.record().is_empty());
    files.finish()
}

#[test]
fn invocation_rejects_mismatched_check_id() -> super::native_fixture::TestResult {
    // Pins exact configuration rejection for an unselected ID.
    let files = super::disk_fixture::Files::new("owned-rejected-bounds")?;
    let case = super::native_fixture::case()?;
    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    configuration.allowed_checks[0].check_id = "different-check".to_owned();
    let selection = super::host_fixture::selection(&case, &["true"])?;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );

    files.finish()
}

#[test]
fn invocation_rejects_registry_valid_check_id_over_local_limit() -> super::native_fixture::TestResult
{
    // Pins the shell's 128-byte identifier limit below Animus's registry bound.
    let files = super::disk_fixture::Files::new("owned-check-id-limit")?;
    let case = super::native_fixture::case()?;
    let check_id = "c".repeat(129);
    let argv = vec!["true".to_owned()];
    let selection = super::host_fixture::selection_with(&case.plan, &check_id, &argv, 1, true)?;
    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    configuration.allowed_checks[0].check_id = check_id;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::native::Context::new(
            configuration,
            selection,
            case.scope,
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::training::native::Failure::Configuration
        )
    );
    files.finish()
}

#[test]
fn exact_invocation_record_limit_is_accepted() -> super::native_fixture::TestResult {
    // Pins the inclusive 65,536-byte serialized invocation-record limit.
    const LIMIT: usize = 65_536;
    let files = super::disk_fixture::Files::new("owned-record-limit")?;
    let case = super::native_fixture::case()?;
    let selection = super::host_fixture::selection(&case, &["true"])?;
    let mut configuration = super::host_fixture::configuration(&files.path, &["true"], 1000, 64);
    configuration.executable_search_path.clear();
    let base = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration.clone(),
        selection,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    let remaining = LIMIT - base.record().len();
    let count = remaining.div_ceil(4099);
    let payload = remaining - 3 * count;
    let quotient = payload / count;
    let remainder = payload % count;
    for index in 0..count {
        let length = quotient + if index < remainder { 1 } else { 0 };
        assert!(length <= 4096);
        configuration
            .executable_search_path
            .push(std::path::PathBuf::from(format!(
                "/{}",
                "x".repeat(length - 1)
            )));
    }
    let first = configuration.executable_search_path[0]
        .to_str()
        .ok_or("UTF-8 fixture path")?;
    assert!(first.len() < 4096);
    configuration.executable_search_path[0] = std::path::PathBuf::from(format!("{first}x"));
    let selection = super::host_fixture::selection(&case, &["true"])?;
    let context = neural_stream_memory_ir_shell::materialization::training::native::Context::new(
        configuration,
        selection,
        case.scope,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(context.record().len(), LIMIT);
    files.finish()
}
