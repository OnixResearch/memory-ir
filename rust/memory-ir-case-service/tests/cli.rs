use std::process::Command;

/// The compiled service binary for this package.
fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_neural-stream-memory-ir-case-service")
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// A malformed invocation reports the usage line verbatim and takes the
/// conventional usage status instead of the runtime failure status.
#[test]
fn malformed_invocation_exits_two_with_the_usage_line() {
    let missing = Command::new(binary()).output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert_eq!(
        stderr_of(&missing),
        "usage: case-memory-service PRIVATE_REPOSITORY"
    );
    assert!(!stderr_of(&missing).contains('"'));

    let extra = Command::new(binary())
        .args(["first", "second"])
        .output()
        .unwrap();
    assert_eq!(extra.status.code(), Some(2));
    assert_eq!(
        stderr_of(&extra),
        "usage: case-memory-service PRIVATE_REPOSITORY"
    );
}

/// A runtime failure reports its own message and exits one, so a supervisor can
/// tell a bad invocation from a repository that cannot be opened.
#[test]
fn runtime_failure_exits_one_with_the_message() {
    let parent = std::env::temp_dir().join(format!("case-cli-{}", std::process::id()));
    let missing_root = parent.join("absent").join("root");
    let output = Command::new(binary()).arg(&missing_root).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr_of(&output);
    assert!(stderr.starts_with("case-memory-service: "), "{stderr}");
    assert!(!stderr.contains('"'), "{stderr}");
    assert!(!missing_root.exists());
}
