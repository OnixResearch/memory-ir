//! Exclusive synthetic-only root; bounded descriptor-relative writes and readback.

use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};

const MAX_FILE_BYTES: u64 = 4_500_000;

pub(super) fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

pub(super) struct Store {
    directory: std::fs::File,
    next_write: u64,
}

impl Store {
    pub(super) fn directory(&self) -> &std::fs::File {
        &self.directory
    }

    pub(super) fn create(root: std::path::PathBuf) -> Result<Self, super::Error> {
        let parent = root
            .parent()
            .ok_or(super::Error::Invalid("private root parent"))?
            .canonicalize()?;
        if parent.ancestors().any(|entry| entry.join(".git").exists()) {
            return Err(super::Error::Invalid("synthetic store inside checkout"));
        }
        if root.file_name().is_none() {
            return Err(super::Error::Invalid("private root name"));
        }
        // A fresh root, not a preexisting foreign path or symlink.
        std::fs::DirBuilder::new().mode(0o700).create(&root)?;
        let fd = rustix::fs::open(
            &root,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::DIRECTORY
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        let directory = std::fs::File::from(fd);
        let metadata = directory.metadata()?;
        if !metadata.is_dir() || metadata.mode() & 0o777 != 0o700 || metadata.nlink() < 2 {
            return Err(super::Error::Invalid("private root permissions"));
        }
        std::fs::File::open(parent)?.sync_all()?;
        Ok(Self {
            directory,
            next_write: 0,
        })
    }

    pub(super) fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 150
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }

    pub(super) fn read(&self, name: &str) -> Result<Vec<u8>, super::Error> {
        if !Self::valid_name(name) {
            return Err(super::Error::Invalid("store filename"));
        }
        let fd = rustix::fs::openat(
            &self.directory,
            name,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::NONBLOCK
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        let file = std::fs::File::from(fd);
        let metadata = file.metadata()?;
        if [
            !metadata.is_file(),
            metadata.mode() & 0o777 != 0o600,
            metadata.nlink() != 1,
            metadata.len() > MAX_FILE_BYTES,
        ]
        .into_iter()
        .any(|invalid| invalid)
        {
            return Err(super::Error::Invalid("store file permissions or size"));
        }
        let capacity_bytes = usize::try_from(metadata.len())
            .map_err(|_| super::Error::Invalid("store size exceeds architecture"))?;
        let mut bytes = Vec::with_capacity(capacity_bytes);
        file.take(MAX_FILE_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)?;
        if u64::try_from(bytes.len()).ok() != Some(metadata.len()) {
            return Err(super::Error::Invalid("store file changed during read"));
        }
        Ok(bytes)
    }

    pub(super) fn matches(&self, name: &str, expected: &[u8]) -> Result<bool, super::Error> {
        Ok(self.read(name)? == expected)
    }

    pub(super) fn absent(&self, name: &str) -> bool {
        Self::valid_name(name)
            && matches!(
                rustix::fs::statat(&self.directory, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW),
                Err(rustix::io::Errno::NOENT)
            )
    }

    pub(super) fn immutable(&mut self, name: &str, bytes: &[u8]) -> Result<(), super::Error> {
        if rustix::fs::statat(&self.directory, name, rustix::fs::AtFlags::SYMLINK_NOFOLLOW).is_ok()
        {
            return Err(super::Error::Invalid("duplicate immutable store file"));
        }
        self.replace(name, bytes)
    }

    pub(super) fn replace(&mut self, name: &str, bytes: &[u8]) -> Result<(), super::Error> {
        if !Self::valid_name(name)
            || !u64::try_from(bytes.len()).is_ok_and(|length| length <= MAX_FILE_BYTES)
        {
            return Err(super::Error::Invalid("store write bounds"));
        }
        self.next_write = self
            .next_write
            .checked_add(1)
            .ok_or(super::Error::Invalid("store write counter"))?;
        let temporary = format!("write-{}", self.next_write);
        let fd = rustix::fs::openat(
            &self.directory,
            temporary.as_str(),
            rustix::fs::OFlags::WRONLY
                | rustix::fs::OFlags::CREATE
                | rustix::fs::OFlags::EXCL
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::from_raw_mode(0o600),
        )
        .map_err(std::io::Error::from)?;
        let mut file = std::fs::File::from(fd);
        file.write_all(bytes)?;
        file.sync_all()?;
        rustix::fs::renameat(&self.directory, temporary.as_str(), &self.directory, name)
            .map_err(std::io::Error::from)?;
        self.directory.sync_all()?;
        if !self.matches(name, bytes)? {
            return Err(super::Error::Invalid("store write readback"));
        }
        Ok(())
    }
}
