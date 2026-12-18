//! Checkout reads observe only the named checkout: neither an exported Git
//! variable nor a replace ref recorded in the repository moves them.

use super::*;

/// Set by a parent test to the private root whose checkouts its child reads.
const CHILD_ROOT: &str = "NS_GIT_ISOLATION_CHILD";
const SOURCE: &str = "research/current/source.txt";
const READS_TEST: &str = "summary_zoom::synthetic::finalevaluator::tests::isolation::exported_git_variables_never_redirect_checkout_reads";
const HANDOFF_TEST: &str = "summary_zoom::synthetic::finalevaluator::handoff::tests::checkout::evidence_only_commit_advances_evidence_head_but_never_pinned_run_head";

/// `HEAD`, `HEAD^{tree}`, the detached check and the clean checks of a clean
/// and a dirty checkout, as the production reads return them.
type Observation = (
    Result<String, String>,
    Result<String, String>,
    Result<(), String>,
    Result<(), String>,
    Result<(), String>,
);

fn observe(clean: &std::path::Path, dirty: &std::path::Path) -> Observation {
    (
        git_revision(clean, "HEAD"),
        git_revision(clean, "HEAD^{tree}"),
        ensure_detached_checkout(clean),
        ensure_clean_checkout(clean),
        ensure_clean_checkout(dirty),
    )
}

fn committed_repository(path: &std::path::Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.join("research/current")).expect("fixture checkout");
    std::fs::write(path.join(SOURCE), bytes).expect("fixture source");
    local_git(path, &["init", "--quiet"]);
    local_git(path, &["add", SOURCE]);
    local_git(
        path,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        ],
    );
}

fn detached_repository(path: &std::path::Path, bytes: &[u8]) {
    committed_repository(path, bytes);
    local_git(path, &["switch", "--quiet", "--detach", "HEAD"]);
}

/// Run one test of this binary in a child whose environment is only `PATH`
/// and `variables`: the way to export a Git variable to the code under test
/// without `std::env::set_var`. Ok once exactly that test ran and passed.
fn child_test(name: &str, variables: &[(&str, std::ffi::OsString)]) -> Result<(), String> {
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", name])
        .env_clear()
        .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
        .envs(variables.iter().map(|(key, value)| (*key, value)))
        .stdin(std::process::Stdio::null())
        .output()
        .expect("test child");
    let report = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && report.contains("test result: ok. 1 passed;") {
        return Ok(());
    }
    Err(format!(
        "{report}{}",
        String::from_utf8_lossy(&output.stderr)
    ))
}

#[test]
fn exported_git_variables_never_redirect_checkout_reads() {
    if let Some(root) = std::env::var_os(CHILD_ROOT) {
        let root = std::path::PathBuf::from(root);
        let observed = observe(&root.join("clean"), &root.join("dirty"));
        std::fs::write(
            root.join("observed.json"),
            serde_json::to_vec(&observed).expect("observation JSON"),
        )
        .expect("child observation");
        return;
    }
    let fixture = Fixture::new(false);
    let root = &fixture.root;
    let (clean, dirty, other) = (root.join("clean"), root.join("dirty"), root.join("other"));
    detached_repository(&clean, b"committed checkout\n");
    detached_repository(&dirty, b"committed checkout\n");
    std::fs::write(
        dirty.join("research/current/untracked.txt"),
        b"not in HEAD\n",
    )
    .expect("untracked file");
    committed_repository(&other, b"another repository\n");
    std::fs::create_dir(root.join("objects")).expect("empty object directory");
    std::fs::write(root.join("ignore-all"), b"*\n").expect("excludes file");
    std::fs::create_dir_all(root.join("home/.config/git")).expect("per-user Git directory");
    std::fs::write(root.join("home/.config/git/ignore"), b"*\n").expect("per-user excludes");
    let expected: Observation = (
        Ok(local_git(&clean, &["rev-parse", "HEAD"])),
        Ok(local_git(&clean, &["rev-parse", "HEAD^{tree}"])),
        Ok(()),
        Ok(()),
        Err("handoff checkout must be clean at the selected source OID".to_string()),
    );
    let other_git = other.join(".git").into_os_string();
    let cases: [(&str, Vec<(&str, std::ffi::OsString)>); 8] = [
        ("no exported Git variable", Vec::new()),
        ("GIT_DIR", vec![("GIT_DIR", other_git.clone())]),
        ("GIT_COMMON_DIR", vec![("GIT_COMMON_DIR", other_git)]),
        (
            "GIT_WORK_TREE",
            vec![("GIT_WORK_TREE", clean.clone().into_os_string())],
        ),
        (
            "GIT_INDEX_FILE",
            vec![("GIT_INDEX_FILE", root.join("no-index").into_os_string())],
        ),
        (
            "GIT_OBJECT_DIRECTORY",
            vec![(
                "GIT_OBJECT_DIRECTORY",
                root.join("objects").into_os_string(),
            )],
        ),
        (
            "GIT_CONFIG_*",
            vec![
                ("GIT_CONFIG_COUNT", "1".into()),
                ("GIT_CONFIG_KEY_0", "core.excludesFile".into()),
                (
                    "GIT_CONFIG_VALUE_0",
                    root.join("ignore-all").into_os_string(),
                ),
            ],
        ),
        ("HOME", vec![("HOME", root.join("home").into_os_string())]),
    ];
    let observation = root.join("observed.json");
    let mut moved = Vec::new();
    for (case, mut variables) in cases {
        variables.push((CHILD_ROOT, root.clone().into_os_string()));
        child_test(READS_TEST, &variables)
            .unwrap_or_else(|report| panic!("{case}: child failed:\n{report}"));
        let observed: Observation =
            serde_json::from_slice(&std::fs::read(&observation).expect("child observation"))
                .expect("observation JSON");
        std::fs::remove_file(&observation).expect("remove only this observation");
        if observed != expected {
            moved.push((case, observed));
        }
    }
    assert_eq!(moved, Vec::new(), "every case must observe {expected:?}");
}

#[test]
fn replace_refs_never_substitute_the_committed_tree() {
    let fixture = Fixture::new(false);
    let checkout = fixture.root.join("checkout");
    detached_repository(&checkout, b"committed checkout\n");
    let head = local_git(&checkout, &["rev-parse", "HEAD"]);
    let tree = local_git(&checkout, &["rev-parse", "HEAD^{tree}"]);
    assert_eq!(git_revision(&checkout, "HEAD^{tree}"), Ok(tree.clone()));
    let empty_tree = local_git(&checkout, &["hash-object", "-t", "tree", "-w", "/dev/null"]);
    let forged = local_git(
        &checkout,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit-tree",
            &empty_tree,
            "-m",
            "forged",
        ],
    );
    local_git(&checkout, &["replace", &head, &forged]);
    assert_eq!(
        (
            git_revision(&checkout, "HEAD"),
            git_revision(&checkout, "HEAD^{tree}"),
            ensure_clean_checkout(&checkout),
        ),
        (Ok(head), Ok(tree), Ok(()))
    );
}

#[test]
fn exported_git_dir_never_moves_another_repository() {
    let fixture = Fixture::new(false);
    let other = fixture.root.join("other");
    committed_repository(&other, b"another repository\n");
    let state = || {
        [
            local_git(&other, &["worktree", "list", "--porcelain"]),
            local_git(&other, &["for-each-ref"]),
            local_git(&other, &["ls-files", "--stage"]),
        ]
    };
    let before = state();
    let home = std::env::var_os("HOME").expect("test home");
    let child = child_test(
        HANDOFF_TEST,
        &[
            ("HOME", home),
            ("GIT_DIR", other.join(".git").into_os_string()),
        ],
    );
    assert_eq!(
        state(),
        before,
        "the handoff fixture wrote to the exported GIT_DIR"
    );
    child
        .unwrap_or_else(|report| panic!("handoff fixture failed with GIT_DIR exported:\n{report}"));
}
