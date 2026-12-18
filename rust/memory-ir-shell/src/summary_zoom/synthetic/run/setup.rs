use super::*;

pub(crate) fn preflight(extra_import_gib: bool) -> Result<(), String> {
    observe_reserve(extra_import_gib)?;
    reject_foreign_builds()
}

fn observe_reserve(extra_import_gib: bool) -> Result<(), String> {
    let free_bytes = free_campaign_filesystem_bytes()?;
    const GIB_BYTES: u64 = 1_073_741_824;
    let reserve_gib_count: u64 = if extra_import_gib { 21 } else { 20 };
    let required_bytes = reserve_gib_count
        .checked_mul(GIB_BYTES)
        .ok_or("reserve byte count overflow")?;
    if free_bytes < required_bytes {
        return Err(
            "physical campaign filesystem free space insufficient for synthetic model".to_string(),
        );
    }
    Ok(())
}

fn free_campaign_filesystem_bytes() -> Result<u64, String> {
    // The first-call parent does not exist before approval. Its existing
    // scratch ancestor is on exactly the filesystem where model assets land.
    const SCRATCH: &str = "<home>/scratch";
    if std::fs::canonicalize(SCRATCH)
        .map_err(|_| "campaign scratch unavailable")?
        .as_path()
        != std::path::Path::new(SCRATCH)
    {
        return Err("campaign scratch is not a canonical physical path".to_string());
    }
    let command = std::process::Command::new("df")
        .args(["-B1", "--output=avail", SCRATCH])
        .output()
        .map_err(|_| "cannot observe physical campaign filesystem")?;
    if !command.status.success() {
        return Err("cannot observe physical campaign filesystem".to_string());
    }
    let text = String::from_utf8(command.stdout).map_err(|_| "invalid reserve observation")?;
    let free_bytes: u64 = text
        .split_whitespace()
        .last()
        .ok_or("missing free-space count")?
        .parse()
        .map_err(|_| "invalid free-space count")?;
    Ok(free_bytes)
}

fn reject_foreign_builds() -> Result<(), String> {
    let processes =
        std::fs::read_dir("/proc").map_err(|_| "cannot observe foreign build processes")?;
    for process in processes {
        let process = process.map_err(|_| "cannot observe foreign build processes")?;
        if !process
            .file_name()
            .to_str()
            .is_some_and(|name| name.bytes().all(|byte| byte.is_ascii_digit()))
        {
            continue;
        }
        inspect_foreign_process(&process)?;
    }
    Ok(())
}

fn inspect_foreign_process(process: &std::fs::DirEntry) -> Result<(), String> {
    let command = match std::fs::read_to_string(process.path().join("comm")) {
        Ok(command) => command,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("foreign process inventory unavailable".to_string()),
    };
    if matches!(command.trim(), "cargo" | "rustc" | "nix-build") {
        return Err("foreign Rust or Nix build is active".to_string());
    }
    if command.trim() == "nix" {
        return inspect_nix_command(process);
    }
    Ok(())
}

fn inspect_nix_command(process: &std::fs::DirEntry) -> Result<(), String> {
    let argv = match std::fs::read(process.path().join("cmdline")) {
        Ok(argv) => argv,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("foreign Nix process inventory unavailable".to_string()),
    };
    if [b"cargo".as_slice(), b"rustc", b"build", b"develop"]
        .iter()
        .any(|needle| argv.windows(needle.len()).any(|part| part == *needle))
    {
        return Err("foreign Rust or Nix build is active".to_string());
    }
    Ok(())
}

pub(crate) fn trusted_parent_chain(parent: &Path) -> Result<(), String> {
    let uid = rustix::process::geteuid().as_raw();
    let nearest = std::fs::symlink_metadata(parent).map_err(|_| "private parent unavailable")?;
    if !nearest.is_dir() || nearest.uid() != uid {
        return Err("private parent is not user owned".to_string());
    }
    for ancestor in parent.ancestors() {
        let metadata =
            std::fs::symlink_metadata(ancestor).map_err(|_| "private ancestor unavailable")?;
        if !trusted_ancestor(&metadata, uid) {
            return Err(
                "private ancestor is group/world writable, symlinked, or untrusted".to_string(),
            );
        }
    }
    Ok(())
}

fn trusted_ancestor(metadata: &std::fs::Metadata, uid: u32) -> bool {
    if !metadata.is_dir() {
        return false;
    }
    if metadata.file_type().is_symlink() {
        return false;
    }
    if metadata.mode() & 0o022 != 0 {
        return false;
    }
    metadata.uid() == 0 || metadata.uid() == uid
}

pub(crate) fn source_roster(
    case: &Case,
    config: &super::super::host::Config,
) -> Result<Vec<super::super::host::Source>, String> {
    let cutoff = config.initial_recorded_minute;
    case.sources
        .iter()
        .filter(|item| item.recorded_minute <= cutoff)
        .map(|item| super::super::authority::source(config, item).map_err(str::to_string))
        .collect()
}

pub(crate) fn initial_epoch_for<'a>(case: &'a Case, arm: &str) -> &'a str {
    match (case.control.as_deref(), arm) {
        (Some("stale_lineage"), "hierarchical_read") => "E0",
        _ => &case.epoch,
    }
}
