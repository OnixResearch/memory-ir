//! Exclusive descriptor-relative private receipts, with ownership and inode readback.

use std::io::Read;
use std::os::unix::fs::MetadataExt;

pub(super) fn require_directory(directory: &std::fs::File) -> Result<(), std::io::Error> {
    let metadata = directory.metadata()?;
    let is_private = metadata.is_dir()
        && metadata.uid() == rustix::process::geteuid().as_raw()
        && metadata.mode() & 0o777 == 0o700
        && metadata.nlink() >= 2;
    if !is_private {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private audit directory metadata",
        ));
    }
    Ok(())
}

pub(super) fn create_file(
    directory: &std::fs::File,
    name: &str,
) -> Result<std::fs::File, std::io::Error> {
    rustix::fs::openat(
        directory,
        name,
        rustix::fs::OFlags::WRONLY
            | rustix::fs::OFlags::CREATE
            | rustix::fs::OFlags::EXCL
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .map(std::fs::File::from)
    .map_err(std::io::Error::from)
}

fn open_read(directory: &std::fs::File, name: &str) -> Result<std::fs::File, std::io::Error> {
    rustix::fs::openat(
        directory,
        name,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map(std::fs::File::from)
    .map_err(std::io::Error::from)
}

fn verify_readback(
    written: &std::fs::File,
    readback: &std::fs::File,
    expected_bytes: usize,
) -> Result<(), std::io::Error> {
    let original = written.metadata()?;
    let metadata = readback.metadata()?;
    let is_original_private_file = metadata.is_file()
        && metadata.uid() == rustix::process::geteuid().as_raw()
        && metadata.mode() & 0o777 == 0o600
        && metadata.nlink() == 1
        && Some(metadata.len()) == u64::try_from(expected_bytes).ok()
        && (metadata.dev(), metadata.ino()) == (original.dev(), original.ino());
    if !is_original_private_file {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private audit metadata",
        ));
    }
    Ok(())
}

pub(super) fn read_back(
    directory: &std::fs::File,
    name: &str,
    bytes: &[u8],
    written: &std::fs::File,
) -> Result<(), std::io::Error> {
    let readback = open_read(directory, name)?;
    verify_readback(written, &readback, bytes.len())?;
    let mut exact = Vec::with_capacity(bytes.len());
    readback
        .take(bytes.len().saturating_add(1) as u64)
        .read_to_end(&mut exact)?;
    if exact.as_slice() != bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private audit readback",
        ));
    }
    Ok(())
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 150
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
