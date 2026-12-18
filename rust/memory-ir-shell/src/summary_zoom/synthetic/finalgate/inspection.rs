use super::*;

/// Fail closed before starting the model unless a separately observed complete
/// selection is bound to the exact current source and frozen input checkout.
/// The physical clock is resampled while each sealed observation is inspected.
pub(crate) fn verify(
    path: &std::path::Path,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<Witness, String> {
    let parent = canonical_campaign_parent()?;
    let witness = bound_witness(path, &parent)?;
    if witness.observer_pid == 0 {
        return Err("final witness observer absent".to_string());
    }
    if witness.observer_pid == std::process::id() {
        return Err("final witness not independently observed".to_string());
    }
    if witness.observed_wall_unix_ns == 0 {
        return Err("final witness time absent".to_string());
    }
    if witness.observed_wall_unix_ns > clock()? {
        return Err("final witness occurs after observation".to_string());
    }
    if witness.development_root == witness.selection_root {
        return Err("final witness not a separate observed selection".to_string());
    }
    let (development, development_sha256, development_wall_ns) = report(
        &witness.development_root,
        super::super::cases::Partition::Development,
        clock,
    )?;
    let (selection, selection_sha256, selection_wall_ns) = report(
        &witness.selection_root,
        super::super::cases::Partition::Selection,
        clock,
    )?;
    assert!(development.startup_ns > 0);
    assert!(selection.startup_ns > 0);
    chronological(&development, &selection, witness.observed_wall_unix_ns)?;
    let startup_ns = development
        .startup_ns
        .checked_add(selection.startup_ns)
        .ok_or("witness startup total overflow")?;
    let is_sealed = development_sha256 == witness.development_sha256
        && selection_sha256 == witness.selection_sha256
        && development.source_commit.len() == 40
        && selection.source_commit == witness.source_commit
        && development.model_store == witness.model_store
        && development.startup_ns == witness.development_startup_ns
        && selection.startup_ns == witness.selection_startup_ns
        && development.completed_wall_unix_ns == witness.development_completed_wall_unix_ns
        && selection.completed_wall_unix_ns == witness.selection_completed_wall_unix_ns
        && startup_ns < CAMPAIGN_STARTUP_NS
        && development.charged_tokens == witness.development_tokens
        && selection.charged_tokens == witness.selection_tokens
        && development_wall_ns == witness.development_wall_ns
        && selection_wall_ns == witness.selection_wall_ns;
    if !is_sealed {
        return Err("final witness no longer binds observed selection".to_string());
    }
    if super::super::run::committed_source_revision()? != witness.source_commit {
        return Err("current source HEAD differs from witnessed selection".to_string());
    }
    Ok(witness)
}

fn bound_witness(path: &std::path::Path, parent: &std::path::Path) -> Result<Witness, String> {
    if path != parent.join("selection-witness/selection-witness.json") {
        return Err("witness path differs from fixed private campaign layout".to_string());
    }
    let root = path.parent().ok_or("final witness root missing")?;
    let bytes = read_private(root, "selection-witness.json")?;
    let witness: Witness = serde_json::from_slice(&bytes).map_err(|_| "final witness malformed")?;
    if witness.schema != SCHEMA {
        return Err("final witness schema changed".to_string());
    }
    checked_reviewer(Reviewer {
        role: &witness.reviewer_role,
        identity: &witness.reviewer_identity,
    })?;
    if witness.development_root != parent.join("partition-development")
        || witness.selection_root != parent.join("partition-selection")
    {
        return Err("witness partition paths differ from fixed campaign layout".to_string());
    }
    let (dev_success, dev_ledger) =
        super::preparation::bind_supervised_partition(parent, "development")?;
    let (selection_success, selection_ledger) =
        super::preparation::bind_supervised_partition(parent, "selection")?;
    let is_development_bound = witness.development_supervisor_success_sha256 == dev_success
        && witness.development_arm_ledger_sha256 == dev_ledger;
    let is_selection_bound = witness.selection_supervisor_success_sha256 == selection_success
        && witness.selection_arm_ledger_sha256 == selection_ledger;
    if !is_development_bound || !is_selection_bound {
        return Err("witness no longer binds supervised DEV and selection".to_string());
    }
    Ok(witness)
}

/// Resolve only the canonical scratch ext4 parent, never HOME or ambient NSS.
pub(crate) fn canonical_campaign_parent() -> Result<std::path::PathBuf, String> {
    use std::os::unix::fs::MetadataExt;
    let parent = std::path::Path::new("<home>/scratch").join(CAMPAIGN_PARENT_NAME);
    if parent
        .canonicalize()
        .map_err(|_| "campaign private parent unavailable")?
        != parent
    {
        return Err("campaign private parent not canonical".to_string());
    }
    super::super::run::trusted_parent_chain(parent.parent().ok_or("campaign parent absent")?)?;
    let metadata =
        std::fs::symlink_metadata(&parent).map_err(|_| "campaign private parent unavailable")?;
    let is_private_parent = metadata.is_dir()
        && !metadata.file_type().is_symlink()
        && metadata.uid() == rustix::process::geteuid().as_raw()
        && metadata.mode() & 0o777 == 0o700;
    if !is_private_parent {
        return Err("campaign private parent not isolated".to_string());
    }
    Ok(parent)
}

pub(in crate::summary_zoom::synthetic) fn checked_campaign_parent(
    path: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let parent = canonical_campaign_parent()?;
    if path != parent.as_path() {
        return Err("campaign private parent differs from canonical scratch".to_string());
    }
    Ok(parent)
}
