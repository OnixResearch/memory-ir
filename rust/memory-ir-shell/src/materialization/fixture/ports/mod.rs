//! Fixture host for the campaign's injected dataset, store, evaluator, and
//! rebuild ports.
//!
//! These adapters read bounded local regular files, opened without blocking,
//! and compute documented binary64 arithmetic. They authenticate nothing and
//! grant no authority.

mod adapters;

type PortFailure = super::super::PortFailure;
type ProductRole = super::super::ports::ProductRole;
type Served = super::super::ports::ServedProduct;
type Written = super::super::ports::WrittenProduct;
type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;

/// Largest complete pilot export the fixture dataset port reads. The frozen
/// producer's export is a few kilobytes; one byte more than this is refused.
pub const PILOT_LIMIT_BYTES: u64 = 1 << 16;

/// One bounded set of local fixture paths.
#[derive(Clone, Debug, PartialEq)]
pub struct Artifacts {
    /// Complete pilot export produced by the frozen trainer.
    pub pilot: std::path::PathBuf,
    /// Complete tensor product path.
    pub tensor: std::path::PathBuf,
    /// Complete transcript product path.
    pub transcript: std::path::PathBuf,
    /// Private output directory used by the bounded write control.
    pub output: std::path::PathBuf,
}

/// Fixture host implementing the campaign's injected ports.
pub struct PilotHost {
    artifacts: Artifacts,
    observed: Option<super::inputs::PilotRows>,
    pub(super) dataset_reads: u32,
    pub(super) serves: Vec<ProductRole>,
    pub(super) writes: Vec<ProductRole>,
    pub(super) evaluations: u64,
    pub(super) authority_checks: u32,
    pub(super) deny_authority_at: Option<u32>,
    pub(super) fenced: u32,
    pub(super) disabled: u32,
    pub(super) fallbacks: u32,
    pub(super) rebuilds: u32,
    pub(super) refused_rebuilds: u32,
    pub(super) in_flight: u64,
}

impl PilotHost {
    /// Configure a host for one bounded artifact set. No path is checked or
    /// opened here; a port whose path cannot be used fails when called.
    #[must_use]
    pub fn new(artifacts: Artifacts) -> Self {
        Self {
            artifacts,
            observed: None,
            dataset_reads: 0,
            serves: Vec::with_capacity(2),
            writes: Vec::with_capacity(2),
            evaluations: 0,
            authority_checks: 0,
            deny_authority_at: None,
            fenced: 0,
            disabled: 0,
            fallbacks: 0,
            rebuilds: 0,
            refused_rebuilds: 0,
            in_flight: 1,
        }
    }

    /// Refuse the authority observation at the given one-based attempt.
    pub const fn deny_authority_at(&mut self, attempt: u32) {
        self.deny_authority_at = Some(attempt);
    }

    /// Number of dataset reads performed.
    #[must_use]
    pub const fn dataset_reads(&self) -> u32 {
        self.dataset_reads
    }

    /// Exact product roles served, in call order.
    #[must_use]
    pub fn serves(&self) -> &[ProductRole] {
        &self.serves
    }

    /// Exact product roles written, in call order.
    #[must_use]
    pub fn writes(&self) -> &[ProductRole] {
        &self.writes
    }

    /// Evaluator port calls.
    #[must_use]
    pub const fn evaluations(&self) -> u64 {
        self.evaluations
    }

    /// Fresh authority observations obtained.
    #[must_use]
    pub const fn authority_checks(&self) -> u32 {
        self.authority_checks
    }

    /// Observed route fences.
    #[must_use]
    pub const fn fenced(&self) -> u32 {
        self.fenced
    }

    /// Observed adapter disablements.
    #[must_use]
    pub const fn disabled(&self) -> u32 {
        self.disabled
    }

    /// Observed fallback executions.
    #[must_use]
    pub const fn fallbacks(&self) -> u32 {
        self.fallbacks
    }

    /// Observed rebuilds.
    #[must_use]
    pub const fn rebuilds(&self) -> u32 {
        self.rebuilds
    }

    /// Rebuild attempts refused by the shell before any port call.
    #[must_use]
    pub const fn refused_rebuilds(&self) -> u32 {
        self.refused_rebuilds
    }

    /// Adapter requests still in flight.
    #[must_use]
    pub const fn in_flight(&self) -> u64 {
        self.in_flight
    }

    /// Return the bounded rows parsed by the last dataset read.
    #[must_use]
    pub fn observed(&self) -> Option<&super::inputs::PilotRows> {
        self.observed.as_ref()
    }

    /// Reported tensor byte count, if the export recorded one.
    #[must_use]
    pub fn reported_tensor_bytes(&self) -> Option<u64> {
        self.observed.as_ref().and_then(|rows| rows.tensor_bytes)
    }

    /// Reported transcript byte count, if the export recorded one.
    #[must_use]
    pub fn reported_transcript_bytes(&self) -> Option<u64> {
        self.observed
            .as_ref()
            .and_then(|rows| rows.transcript_bytes)
    }

    /// Path of one product role.
    fn path_for(&self, role: ProductRole) -> &std::path::Path {
        if matches!(role, ProductRole::Transcript) {
            self.artifacts.transcript.as_path()
        } else {
            self.artifacts.tensor.as_path()
        }
    }

    /// Read one complete bounded product, refusing a changed size. An empty
    /// size or one above the role's ceiling is refused unread, and at most one
    /// byte past the expected size is ever read.
    fn read_product(
        &mut self,
        role: ProductRole,
        expected_bytes: u64,
    ) -> Result<Served, PortFailure> {
        if !usize::try_from(expected_bytes)
            .is_ok_and(|bytes| (1..=product_ceiling(role)).contains(&bytes))
        {
            return Err(PortFailure::Unavailable);
        }
        let file = open_input(self.path_for(role))?;
        let bytes =
            read_bounded(file, expected_bytes).map_err(|_error| PortFailure::MissingCapability)?;
        // A short or padded read is never a complete product.
        let Ok(observed_bytes) = u64::try_from(bytes.len()) else {
            return Err(PortFailure::Unavailable);
        };
        if observed_bytes != expected_bytes {
            return Err(PortFailure::Unavailable);
        }
        self.serves.push(role);
        debug_assert!(observed_bytes >= 1);
        Ok(Served { role, bytes })
    }

    /// Write one complete bounded product into the private output directory.
    /// One host writes at most two products; a further write is refused.
    fn write_product(&mut self, role: ProductRole, text: &str) -> Result<Written, PortFailure> {
        if self.writes.len() >= 2 {
            return Err(PortFailure::Unavailable);
        }
        if text.len() > product_ceiling(role) {
            return Err(PortFailure::Unavailable);
        }
        let name = if role == ProductRole::Tensor {
            "tensor.txt"
        } else {
            "transcript.txt"
        };
        let mut file = open_product(&self.artifacts.output, name)
            .map_err(|_error| PortFailure::Unavailable)?;
        let observed = replace_contents(&mut file, text.as_bytes())
            .map_err(|_error| PortFailure::Unavailable)?;
        let Ok(complete_bytes) = u64::try_from(text.len()) else {
            return Err(PortFailure::Unavailable);
        };
        if observed != complete_bytes {
            return Err(PortFailure::Unavailable);
        }
        self.writes.push(role);
        debug_assert!(self.writes.len() <= 2);
        Ok(Written {
            role,
            bytes: observed,
        })
    }
}

/// Open one product leaf for writing beneath the output directory.
///
/// Neither the directory nor the leaf is opened through a symbolic link, the
/// leaf is never opened blocking, and it must be a regular single-link file
/// before anything is written, so the write cannot reach a file elsewhere.
/// The directory is opened as a path, so it needs search permission only.
fn open_product(directory: &std::path::Path, leaf: &str) -> std::io::Result<std::fs::File> {
    // A trailing slash would make the last component resolve through a
    // symbolic link despite O_NOFOLLOW; rebuilt components carry none.
    let directory: std::path::PathBuf = directory.components().collect();
    let directory = rustix::fs::open(
        &directory,
        rustix::fs::OFlags::PATH
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )?;
    let descriptor = rustix::fs::openat(
        &directory,
        leaf,
        rustix::fs::OFlags::WRONLY
            | rustix::fs::OFlags::CREATE
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::from_raw_mode(0o666),
    )?;
    let file = std::fs::File::from(descriptor);
    let metadata = file.metadata()?;
    if !metadata.is_file() || std::os::unix::fs::MetadataExt::nlink(&metadata) != 1 {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    debug_assert!(metadata.is_file());
    Ok(file)
}

/// Replace the contents of one checked product file and report the size
/// observed afterwards on the same descriptor.
fn replace_contents(file: &mut std::fs::File, bytes: &[u8]) -> std::io::Result<u64> {
    file.set_len(0)?;
    std::io::Write::write_all(file, bytes)?;
    Ok(file.metadata()?.len())
}

/// Largest complete product of one role: the scalar codec's bound.
const fn product_ceiling(role: ProductRole) -> usize {
    if matches!(role, ProductRole::Tensor) {
        crate::materialization::scalar::TENSOR_LIMIT_BYTES
    } else {
        crate::materialization::scalar::TRANSCRIPT_LIMIT_BYTES
    }
}

/// Read at most one byte past `limit`, so a longer input is seen to be longer
/// without being read any further.
fn read_bounded(file: std::fs::File, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, limit.saturating_add(1)),
        &mut bytes,
    )?;
    Ok(bytes)
}

/// Open one local input for reading without blocking. Only a regular file is
/// read, so a FIFO, device or directory is refused before any byte is read
/// instead of waiting for a writer.
fn open_input(path: &std::path::Path) -> Result<std::fs::File, PortFailure> {
    let file = std::fs::File::from(
        rustix::fs::open(
            path,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_error| PortFailure::MissingCapability)?,
    );
    if !file.metadata().is_ok_and(|metadata| metadata.is_file()) {
        return Err(PortFailure::MissingCapability);
    }
    Ok(file)
}
