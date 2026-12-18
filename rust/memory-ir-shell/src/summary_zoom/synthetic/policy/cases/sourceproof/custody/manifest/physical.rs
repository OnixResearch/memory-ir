//! Authenticate physical executable inodes and committed Python blobs.

use super::*;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binary {
    pub(super) path: String,
    pub(super) sha256: String,
    #[serde(rename = "byte_length")]
    pub(super) byte_length_bytes: u64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PythonBlob {
    pub(super) git_blob_oid: String,
    pub(super) sha256: String,
    #[serde(rename = "byte_length")]
    pub(super) byte_length_bytes: u64,
}

pub(super) fn verified_binary(
    root: &std::path::Path,
    name: &str,
    bound: &Binary,
) -> Result<(), String> {
    let path = root.join("target/cargo/debug").join(name);
    let initial =
        std::fs::symlink_metadata(&path).map_err(|_| "tag-bound physical CLI unavailable")?;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000) // Linux O_NOFOLLOW | O_NONBLOCK
        .open(&path)
        .map_err(|_| "tag-bound physical CLI unavailable")?;
    let metadata = file
        .metadata()
        .map_err(|_| "tag-bound physical CLI changed")?;
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic)
        .map_err(|_| "tag-bound physical CLI is not ELF")?;
    file.rewind()
        .map_err(|_| "tag-bound physical CLI changed")?;
    // Same-UID malicious in-place mutation is outside this owner-only custody threat model.
    if bound.path != path.to_str().ok_or("tag-bound CLI path malformed")?
        || !lower_hex(&bound.sha256, 64)
    {
        return Err("tag-bound physical CLI bytes or owner metadata differ".to_string());
    }
    if !initial.file_type().is_file()
        || !metadata.is_file()
        || (initial.dev(), initial.ino()) != (metadata.dev(), metadata.ino())
    {
        return Err("tag-bound physical CLI bytes or owner metadata differ".to_string());
    }
    if metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o777 != 0o700
        || metadata.nlink() != 1
    {
        return Err("tag-bound physical CLI bytes or owner metadata differ".to_string());
    }
    if metadata.len() == 0 || metadata.len() != bound.byte_length_bytes || magic != *b"\x7fELF" {
        return Err("tag-bound physical CLI bytes or owner metadata differ".to_string());
    }
    if sha256(&file)? != bound.sha256 {
        return Err("tag-bound physical CLI bytes or owner metadata differ".to_string());
    }
    Ok(())
}

pub(super) fn verified_script(
    root: &std::path::Path,
    name: &str,
    bound: &PythonBlob,
) -> Result<(), String> {
    let path = root.join(name);
    let metadata =
        std::fs::symlink_metadata(&path).map_err(|_| "tag-bound Python source unavailable")?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > 262_144 {
        return Err("tag-bound Python source metadata invalid".to_string());
    }
    if metadata.len() != bound.byte_length_bytes
        || !lower_hex(&bound.git_blob_oid, 40)
        || !lower_hex(&bound.sha256, 64)
    {
        return Err("tag-bound Python source metadata invalid".to_string());
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0o400000 | 0o4000) // Linux O_NOFOLLOW | O_NONBLOCK
        .open(&path)
        .map_err(|_| "tag-bound Python source unavailable")?;
    if !file
        .metadata()
        .map_err(|_| "tag-bound Python source unavailable")?
        .is_file()
    {
        return Err("tag-bound Python source metadata invalid".to_string());
    }
    let mut bytes = Vec::with_capacity(usize::try_from(bound.byte_length_bytes).unwrap_or(0));
    file.take(262_145)
        .read_to_end(&mut bytes)
        .map_err(|_| "tag-bound Python source unavailable")?;
    if bytes.len() as u64 != bound.byte_length_bytes
        || format!("{:x}", sha2::Sha256::digest(&bytes)) != bound.sha256
    {
        return Err("tag-bound Python source differs from committed Git blob".to_string());
    }
    if git_text(root, &["rev-parse", "--verify", &format!("HEAD:{name}")])? != bound.git_blob_oid
        || git_bytes(root, &["cat-file", "blob", &format!("HEAD:{name}")])? != bytes
    {
        return Err("tag-bound Python source differs from committed Git blob".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn cli_rejects_same_length_replacement_weakened_mode_and_second_inode_link() {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "summary-zoom-build-claim-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let directory = root.join("target/cargo/debug");
        std::fs::create_dir_all(&directory).expect("isolated physical CLI fixture");
        let path = directory.join(BINARIES[0]);
        let original = b"\x7fELFabc";
        std::fs::write(&path, original).expect("physical CLI fixture bytes");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
            .expect("physical CLI fixture mode");
        let mut record = Binary {
            path: path.to_str().expect("CLI fixture path").to_owned(),
            sha256: format!("{:x}", sha2::Sha256::digest(original)),
            byte_length_bytes: original.len() as u64,
        };
        assert!(verified_binary(&root, BINARIES[0], &record).is_ok());
        std::fs::write(&path, b"xxxxxxx").expect("same-length corruption");
        record.sha256 = format!("{:x}", sha2::Sha256::digest(b"xxxxxxx"));
        assert!(
            verified_binary(&root, BINARIES[0], &record).is_err(),
            "matching hash is not sufficient without ELF magic"
        );
        record.sha256 = format!("{:x}", sha2::Sha256::digest(original));
        assert!(verified_binary(&root, BINARIES[0], &record).is_err());
        std::fs::write(&path, original).expect("restore fixture");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("weaken CLI mode");
        assert!(verified_binary(&root, BINARIES[0], &record).is_err());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
            .expect("restore CLI mode");
        let linked = directory.join("alias");
        std::fs::hard_link(&path, &linked).expect("second inode link");
        assert!(verified_binary(&root, BINARIES[0], &record).is_err());
        std::fs::remove_file(linked).expect("remove fixture link");
        record.path.push_str(".alternate");
        assert!(verified_binary(&root, BINARIES[0], &record).is_err());
        std::fs::remove_dir_all(root).expect("remove isolated fixture");
    }
}
