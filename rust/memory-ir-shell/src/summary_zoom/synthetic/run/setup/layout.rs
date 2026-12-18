//! Fixed private campaign layout and descriptor custody.

use super::*;

/// The pinned supervisor creates these exact directories after its BOOTTIME
/// campaign claim; the runner must not create or redirect either one.
pub(crate) fn validate_campaign_paths(options: &Options) -> Result<(), String> {
    let canonical_parent = super::super::finalgate::canonical_campaign_parent()?;
    if options.campaign_parent.as_path() != canonical_parent.as_path() {
        return Err("synthetic private paths differ from supervised campaign layout".to_string());
    }
    validate_partition_paths(options)
}

pub(super) fn validate_partition_paths(options: &Options) -> Result<(), String> {
    let parent = &options.campaign_parent;
    let directory = if options.partition == Partition::Development {
        "partition-development"
    } else if options.partition == Partition::Selection {
        "partition-selection"
    } else if options.partition == Partition::Final {
        "partition-final"
    } else {
        return Err("unregistered campaign partition".to_string());
    };
    let root = parent.join(directory);
    if !parent.is_absolute()
        || options.private_root.as_os_str() != root.as_os_str()
        || options.model_store.as_os_str() != parent.join("model-store").as_os_str()
    {
        return Err("synthetic private paths differ from supervised campaign layout".to_string());
    }
    existing_private_directory(parent)?;
    existing_private_directory(&options.private_root)?;
    existing_private_directory(&options.model_store)?;
    if options.partition == Partition::Selection {
        let development = parent.join("partition-development");
        if options.development_root.as_deref().map(Path::as_os_str) != Some(development.as_os_str())
        {
            return Err("selection development path differs from supervised layout".to_string());
        }
        existing_private_directory(&development)?;
    }
    if options.partition == Partition::Final {
        let witness_root = parent.join("selection-witness");
        let witness = witness_root.join("selection-witness.json");
        if options.final_witness.as_deref().map(Path::as_os_str) != Some(witness.as_os_str())
            || options.development_root.is_some()
        {
            return Err("final witness path differs from supervised layout".to_string());
        }
        existing_private_directory(&witness_root)?;
        let metadata = std::fs::symlink_metadata(&witness)
            .map_err(|_| "supervised final witness unavailable")?;
        if !metadata.file_type().is_file() || metadata.uid() != rustix::process::geteuid().as_raw()
        {
            return Err("supervised final witness unavailable".to_string());
        }
        if metadata.mode() & 0o777 != 0o600 || metadata.nlink() != 1 {
            return Err("supervised final witness unavailable".to_string());
        }
    }
    Ok(())
}

fn existing_private_directory(path: &Path) -> Result<(), String> {
    trusted_parent_chain(path)?;
    let metadata =
        std::fs::symlink_metadata(path).map_err(|_| "supervised private directory unavailable")?;
    let canonical = path
        .canonicalize()
        .map_err(|_| "supervised private directory moved")?;
    if !private_root_metadata(&metadata) || canonical.as_os_str() != path.as_os_str() {
        return Err("supervised private directory moved or not owner-only".to_string());
    }
    Ok(())
}

pub(crate) fn open_supervised_partition_root(options: &Options) -> Result<File, String> {
    validate_campaign_paths(options)?;
    let directory = open_private_root(&options.private_root)?;
    if std::fs::read_dir(&options.private_root)
        .map_err(|_| "supervised partition root unavailable")?
        .next()
        .is_some()
    {
        return Err("supervised partition root was not empty".to_string());
    }
    Ok(directory)
}

pub(crate) fn private_campaign_root(root: &Path) -> Result<File, String> {
    validate_root_placement(root)?;
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(root)
        .map_err(|_| "cannot create private synthetic campaign root")?;
    open_private_root(root)
}

fn validate_root_placement(root: &Path) -> Result<(), String> {
    if !root.is_absolute() {
        return Err("private root must be absolute".to_string());
    }
    let parent = root
        .parent()
        .ok_or("private root has no parent")?
        .canonicalize()
        .map_err(|_| "private root parent unavailable")?;
    trusted_parent_chain(root.parent().ok_or("private root has no parent")?)?;
    require_isolated_root(root, &parent)
}

fn require_isolated_root(root: &Path, parent: &Path) -> Result<(), String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root unavailable")?
        .canonicalize()
        .map_err(|_| "checkout root unavailable")?;
    if parent.starts_with(checkout) {
        return Err("private root is not a new isolated non-Git directory".to_string());
    }
    if std::fs::symlink_metadata(root).is_ok() {
        return Err("private root is not a new isolated non-Git directory".to_string());
    }
    Ok(())
}

fn open_private_root(root: &Path) -> Result<File, String> {
    let descriptor = rustix::fs::open(
        root,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| "cannot retain private campaign root")?;
    let directory = File::from(descriptor);
    check_private_descriptor(&directory)?;
    directory
        .sync_all()
        .map_err(|_| "private root durability failed")?;
    Ok(directory)
}

fn check_private_descriptor(directory: &File) -> Result<(), String> {
    let metadata = directory
        .metadata()
        .map_err(|_| "private root readback failed")?;
    if !private_root_metadata(&metadata) {
        return Err("private root ownership/mode changed".to_string());
    }
    Ok(())
}

fn private_root_metadata(metadata: &std::fs::Metadata) -> bool {
    if !metadata.is_dir() {
        return false;
    }
    if metadata.uid() != rustix::process::geteuid().as_raw() {
        return false;
    }
    if metadata.mode() & 0o777 != 0o700 {
        return false;
    }
    metadata.nlink() >= 2
}
