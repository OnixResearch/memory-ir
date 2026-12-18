use std::io::Read;
use std::os::unix::fs::MetadataExt;

pub(super) struct Batch<'a, L> {
    pub permit: &'a neural_stream_memory_ir_core::materialization::build::ReadPermit,
    pub lease: &'a mut L,
    pub failure: &'a mut Option<super::FileFailure>,
}

impl<L: super::ContentLease> Batch<'_, L> {
    pub fn checkpoint(&mut self) -> Result<i64, crate::materialization::PortFailure> {
        let now = self.lease.checkpoint()?;
        neural_stream_memory_ir_core::materialization::build::check_read_time(self.permit, now)
            .map_err(|error| match error {
                neural_stream_memory_ir_core::materialization::build::ReadTimeError::Expired => crate::materialization::PortFailure::Timeout,
                neural_stream_memory_ir_core::materialization::build::ReadTimeError::BeforeGrant => crate::materialization::PortFailure::Unavailable,
            })?;
        Ok(now)
    }

    pub fn read(
        &mut self,
        root: &std::fs::File,
        entry: &super::ProductFile,
        index: u8,
    ) -> Result<super::ProductBytes, crate::materialization::PortFailure> {
        self.checkpoint()?;
        let flags = rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NONBLOCK;
        let descriptor =
            rustix::fs::openat(root, entry.leaf.as_path(), flags, rustix::fs::Mode::empty())
                .map_err(|_error| self.record(super::FileFailure::Io))?;
        let mut file = std::fs::File::from(descriptor);
        let before = file
            .metadata()
            .map_err(|_error| self.record(super::FileFailure::Io))?;
        if !before.is_file() || before.nlink() != 1 {
            return Err(self.record(super::FileFailure::Kind));
        }
        let ceiling = self
            .permit
            .probe_ceilings()
            .get(usize::from(index))
            .copied()
            .ok_or_else(|| self.record(super::FileFailure::Mapping))?;
        let limit_bytes = usize::try_from(ceiling)
            .map_err(|_error| self.record(super::FileFailure::Allocation))?;
        let (bytes, is_complete) = self.collect(&mut file, limit_bytes)?;
        self.checkpoint()?;
        let after = file
            .metadata()
            .map_err(|_error| self.record(super::FileFailure::Io))?;
        let is_unchanged =
            unchanged(&before, &after).map_err(|_error| self.record(super::FileFailure::Io))?;
        debug_assert!(bytes.len() <= limit_bytes);
        debug_assert!(limit_bytes > 0);
        Ok(super::ProductBytes {
            role: entry.reference.role,
            store: entry.reference.store,
            complete: is_complete && is_unchanged,
            bytes,
        })
    }

    fn collect(
        &mut self,
        file: &mut std::fs::File,
        limit_bytes: usize,
    ) -> Result<(Vec<u8>, bool), crate::materialization::PortFailure> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(limit_bytes)
            .map_err(|_error| self.record(super::FileFailure::Allocation))?;
        let mut buffer = [0_u8; 8192];
        while bytes.len() < limit_bytes {
            self.checkpoint()?;
            let amount = buffer.len().min(limit_bytes.saturating_sub(bytes.len()));
            let count = file
                .read(&mut buffer[..amount])
                .map_err(|_error| self.record(super::FileFailure::Io))?;
            if count == 0 {
                return Ok((bytes, true));
            }
            debug_assert!(count <= amount);
            bytes.extend_from_slice(&buffer[..count]);
        }
        debug_assert_eq!(bytes.len(), limit_bytes);
        Ok((bytes, false))
    }

    fn record(&mut self, observed: super::FileFailure) -> crate::materialization::PortFailure {
        *self.failure = Some(observed);
        crate::materialization::PortFailure::Unavailable
    }
}

fn unchanged(before: &std::fs::Metadata, after: &std::fs::Metadata) -> std::io::Result<bool> {
    let identity = (before.dev(), before.ino(), before.nlink(), before.mode());
    let current = (after.dev(), after.ino(), after.nlink(), after.mode());
    let version = (before.len(), before.ctime(), before.ctime_nsec());
    let latest = (after.len(), after.ctime(), after.ctime_nsec());
    Ok(identity == current && version == latest && before.modified()? == after.modified()?)
}
