use std::io::Read;

const OPEN_FLAGS: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::CLOEXEC)
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::NONBLOCK);

fn directory(root: &std::fs::File, name: &str) -> Result<std::fs::File, super::Error> {
    rustix::fs::openat(
        root,
        name,
        OPEN_FLAGS | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .map(std::fs::File::from)
    .map_err(|_error| super::Error::Io)
}

fn root(path: &str) -> Result<std::fs::File, super::Error> {
    rustix::fs::open(
        path,
        OPEN_FLAGS | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .map(std::fs::File::from)
    .map_err(|_error| super::Error::Io)
}

fn record(root: &std::fs::File, name: &str) -> Result<Vec<u8>, super::Error> {
    let descriptor = rustix::fs::openat(root, name, OPEN_FLAGS, rustix::fs::Mode::empty())
        .map_err(|_error| super::Error::Io)?;
    let file = std::fs::File::from(descriptor);
    if rustix::fs::fstatfs(&file)
        .map_err(|_error| super::Error::Io)?
        .f_type
        != rustix::fs::fstatfs(root)
            .map_err(|_error| super::Error::Io)?
            .f_type
        || !file
            .metadata()
            .map_err(|_error| super::Error::Io)?
            .is_file()
    {
        return Err(super::Error::Filesystem);
    }
    bounded(file)
}

fn bounded(reader: impl Read) -> Result<Vec<u8>, super::Error> {
    let mut bytes = Vec::new();
    reader
        .take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_error| super::Error::Io)?;
    if bytes.len() > 4096 {
        return Err(super::Error::RecordLimit);
    }
    Ok(bytes)
}

pub(super) fn observe() -> Result<super::Observation, super::Error> {
    let process_id = std::process::id();
    let proc = root("/proc")?;
    if rustix::fs::fstatfs(&proc)
        .map_err(|_error| super::Error::Io)?
        .f_type
        != rustix::fs::PROC_SUPER_MAGIC
    {
        return Err(super::Error::Filesystem);
    }
    let process = directory(&proc, &process_id.to_string())?;
    let before = record(&process, "cgroup")?;
    debug_assert!(before.len() <= 4096);
    debug_assert_ne!(process_id, 0);
    let mut group = root("/sys/fs/cgroup")?;
    // Linux UAPI linux/magic.h: CGROUP2_SUPER_MAGIC.
    if rustix::fs::fstatfs(&group)
        .map_err(|_error| super::Error::Io)?
        .f_type
        != 0x6367_7270
    {
        return Err(super::Error::Filesystem);
    }
    for part in super::codec::membership(&before)? {
        group = directory(&group, part)?;
    }
    if rustix::fs::fstatfs(&group)
        .map_err(|_error| super::Error::Io)?
        .f_type
        != 0x6367_7270
    {
        return Err(super::Error::Filesystem);
    }
    super::codec::process_present(&record(&group, "cgroup.procs")?, process_id)?;
    let maximum_bytes = super::codec::maximum(&record(&group, "memory.max")?)?;
    let swap_maximum_bytes = super::codec::maximum(&record(&group, "memory.swap.max")?)?;
    super::codec::process_present(&record(&group, "cgroup.procs")?, process_id)?;
    let after = record(&process, "cgroup")?;
    let membership_identity = super::codec::identity([&before, &after])?;
    Ok(super::Observation {
        process_id,
        membership_identity,
        maximum_bytes,
        swap_maximum_bytes,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn kernel_descriptors_reject_symlink_leaves() {
        let proc = super::root("/proc").unwrap();
        assert!(super::directory(&proc, "self").is_err());
        assert!(super::record(&proc, "self").is_err());
        let version = super::record(&proc, "version").unwrap();
        assert!(!version.is_empty());
        assert!(version.len() <= 4096);
    }

    #[test]
    fn overrun_probe_does_not_drain_unbounded_input() {
        let mut input = std::io::Cursor::new(vec![1; 8192]);
        assert_eq!(
            super::bounded(&mut input),
            Err(crate::materialization::build::memory::Error::RecordLimit)
        );
        assert_eq!(input.position(), 4097);
    }

    #[test]
    fn bounded_read_requires_complete_record() {
        assert_eq!(super::bounded(&b"max\n"[..]), Ok(b"max\n".to_vec()));
        assert_eq!(super::bounded(&vec![1; 4096][..]).unwrap().len(), 4096);
        assert_eq!(
            super::bounded(&vec![1; 4097][..]),
            Err(crate::materialization::build::memory::Error::RecordLimit)
        );
    }

    // Pins propagation of a kernel-reader error instead of accepting a prefix.
    #[test]
    fn bounded_reports_reader_errors_as_io() {
        struct Fails;

        impl std::io::Read for Fails {
            fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("test reader failure"))
            }
        }

        assert_eq!(
            super::bounded(Fails),
            Err(crate::materialization::build::memory::Error::Io)
        );
    }

    // Pins rejection of directory records as a filesystem error.
    #[test]
    fn record_rejects_directory_objects_as_filesystem_errors() {
        struct TemporaryDirectory(std::path::PathBuf);

        impl Drop for TemporaryDirectory {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let path = loop {
            let path = std::env::temp_dir().join(format!(
                "memory-reader-test-{}-{}",
                std::process::id(),
                NEXT_TEMP_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary test directory: {error}"),
            }
        };
        let _temporary = TemporaryDirectory(path.clone());
        std::fs::create_dir(path.join("nested")).unwrap();
        let root = std::fs::File::open(path).unwrap();
        assert_eq!(
            super::record(&root, "nested"),
            Err(crate::materialization::build::memory::Error::Filesystem)
        );
    }
}
