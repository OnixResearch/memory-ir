//! Git adapter for the synthetic shell's committed-source reads.
//!
//! `git -C <checkout>` does not override `GIT_DIR`, `GIT_WORK_TREE`,
//! `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_COMMON_DIR` or
//! `GIT_CONFIG_*`, so an inherited environment (a Git hook, `git rebase -x`)
//! would choose another repository, index, object store or configuration for
//! every revision, status and committed-blob read. The checkout argument must
//! be the only thing that selects the repository.

/// `git --no-optional-locks --no-replace-objects -C <checkout>`, ready for its
/// subcommand arguments.
///
/// The child environment is cleared and holds only `PATH`, which finds `git`
/// exactly as the inherited environment would. `HOME` and `XDG_CONFIG_HOME`
/// are left out on purpose: without them Git reads no per-user configuration
/// or excludes file, either of which could hide an untracked file from a
/// clean-checkout check. `--no-replace-objects` makes object reads ignore
/// `refs/replace/`, so `HEAD^{tree}` and `cat-file blob HEAD:<path>` return
/// the committed objects, not substitutes recorded beside them.
pub(super) fn command(checkout: &std::path::Path) -> std::process::Command {
    let mut command = std::process::Command::new("git");
    command.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
        .arg("--no-optional-locks")
        .arg("--no-replace-objects")
        .arg("-C")
        .arg(checkout);
    command
}
