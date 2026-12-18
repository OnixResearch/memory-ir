// This test invokes itself once in a fresh process. The child has no ledger state.
#[test]
fn fresh_process_refuses_prior_intent() -> super::native_fixture::TestResult {
    let id = super::training_fixtures::id(91);
    if let Some(root) = std::env::var_os("NS_RESERVATION_CHILD") {
        let directory = std::fs::File::open(&root).map_err(|error| error.to_string())?;
        let mut ledger = neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(directory).map_err(|error| format!("{error:?}"))?;
        let result = ledger.reserve(id);
        assert!(result.is_err());
        assert!(
            matches!(result, Err(neural_stream_memory_ir_shell::materialization::training::native::reservation::Error::Publication(report)) if matches!(report.disposition, durable_file_publication::core::PublicationDisposition::DestinationExists { .. }))
        );
        std::fs::write(
            std::path::Path::new(&root).join("restart-observed"),
            std::process::id().to_string(),
        )
        .map_err(|error| error.to_string())?;
        return Ok(());
    }
    let files = super::disk_fixture::Files::new("reservation-process")?;
    let mut ledger =
        neural_stream_memory_ir_shell::materialization::training::native::reservation::Ledger::new(
            files.root()?,
        )
        .map_err(|error| format!("{error:?}"))?;
    assert!(ledger.reserve(id).is_ok());
    drop(ledger);
    assert!(!files.path.join("restart-observed").exists());
    let binary = std::env::current_exe().map_err(|error| error.to_string())?;
    let status = std::process::Command::new(
        std::path::Path::new(env!("NS_NATIVE_TEST_BIN")).join("timeout"),
    )
    .args(["--signal=KILL", "5"])
    .arg(binary)
    .args([
        "--exact",
        "reservation_restart::fresh_process_refuses_prior_intent",
    ])
    .env_clear()
    .env("NS_RESERVATION_CHILD", &files.path)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .status()
    .map_err(|error| error.to_string())?;
    assert!(status.success());
    assert_eq!(status.code(), Some(0));
    let child = std::fs::read_to_string(files.path.join("restart-observed"))
        .map_err(|error| error.to_string())?;
    let pid = child.parse::<u32>().map_err(|error| error.to_string())?;
    assert_ne!(pid, 0);
    assert_ne!(pid, std::process::id());
    files.finish()
}
