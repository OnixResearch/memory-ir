//! Approved synthetic or rights-cleared fixture export, without a bypass for
//! restricted or purge-eligible bytes. This is not a canonical repository.

use std::io::Read;
use std::os::unix::fs::MetadataExt;

mod authority;
mod check;

pub use authority::{CurrentExportAuthority, CurrentExportObservation, ExportTarget};

const MAX_FIXTURE_BYTES: usize = 4_194_304;
const ENTRY_OVERHEAD_BYTES: usize = 37;
const ADAPTER: &str = "summary-zoom-fixture-file.v1";

/// One independently reviewed exact source or derived byte stream.
pub struct Entry<'a> {
    /// Current and recorded reviewed placement facts.
    pub facts: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    /// Exact bytes independently bound to `facts.content_identity`.
    pub bytes: &'a [u8],
}

/// Complete fixture, including a summary and its model-input-bearing manifest.
pub struct Fixture<'a> {
    /// At least one immutable original source.
    pub sources: &'a [Entry<'a>],
    /// Canonical summary payload.
    pub summary: Entry<'a>,
    /// Canonical lineage manifest, including generation input when present.
    pub manifest: Entry<'a>,
    /// Reserved for cached projections; tracked export rejects them until
    /// their dependency witness is independently checked.
    pub caches: &'a [Entry<'a>],
}

/// Only an observed write and independent readback yields this public receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    /// Exact identity of approved fixture bytes.
    pub fixture_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Adapter that observed durable publication and exact readback.
    pub adapter: &'static str,
}

/// No denied operation returns a restricted identity or path.
#[derive(Debug)]
pub enum Error {
    /// Placement decision denied all effects.
    Denied,
    /// Material requires a governed store, not a Git fixture.
    GovernedOnly,
    /// Supplied bytes, size, or destination do not match the approved input.
    Invalid,
    /// A disk effect failed or durability is not known; no receipt is emitted.
    Uncertain,
}

fn identity(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

struct EncodedFixture {
    bytes: Vec<u8>,
}

impl EncodedFixture {
    fn append_entry(&mut self, entry: &Entry<'_>) -> Result<(), Error> {
        if entry.bytes.is_empty() || entry.bytes.len() > MAX_FIXTURE_BYTES {
            return Err(Error::Invalid);
        }
        if entry.facts.content_identity != identity(entry.bytes) {
            return Err(Error::Invalid);
        }
        let length_bytes = u32::try_from(entry.bytes.len()).map_err(|_| Error::Invalid)?;
        let total_bytes = self
            .bytes
            .len()
            .checked_add(ENTRY_OVERHEAD_BYTES)
            .and_then(|value| value.checked_add(entry.bytes.len()))
            .ok_or(Error::Invalid)?;
        if total_bytes > MAX_FIXTURE_BYTES {
            return Err(Error::Invalid);
        }
        self.bytes
            .extend_from_slice(&entry.facts.content_identity.digest_bytes());
        self.bytes.extend_from_slice(&length_bytes.to_le_bytes());
        self.bytes.extend_from_slice(entry.bytes);
        debug_assert!(self.bytes.len() <= MAX_FIXTURE_BYTES);
        Ok(())
    }
}

fn approved(
    fixture: &Fixture<'_>,
    authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
) -> Result<Vec<u8>, Error> {
    if fixture.sources.len() > 64 || !fixture.caches.is_empty() {
        return Err(Error::Invalid);
    }
    let sources = fixture.sources.iter().map(|entry| &entry.facts);
    let derived =
        core::iter::once(&fixture.summary.facts).chain(core::iter::once(&fixture.manifest.facts));
    match neural_stream_memory_ir_core::summary_zoom::storage::decide(sources, derived, authority) {
        neural_stream_memory_ir_core::summary_zoom::storage::Decision::Denied => {
            return Err(Error::Denied);
        }
        neural_stream_memory_ir_core::summary_zoom::storage::Decision::GovernedOnly => {
            return Err(Error::GovernedOnly);
        }
        neural_stream_memory_ir_core::summary_zoom::storage::Decision::TrackApproved => {}
    }
    let mut capacity_bytes = b"NS-ZOOM-TRACKED-V1\n".len().saturating_add(4);
    for entry in fixture
        .sources
        .iter()
        .chain([&fixture.summary, &fixture.manifest])
    {
        if entry.bytes.is_empty() || entry.bytes.len() > MAX_FIXTURE_BYTES {
            return Err(Error::Invalid);
        }
        let guarded_bytes = capacity_bytes
            .checked_add(ENTRY_OVERHEAD_BYTES)
            .and_then(|total| total.checked_add(entry.bytes.len()))
            .ok_or(Error::Invalid)?;
        if guarded_bytes > MAX_FIXTURE_BYTES {
            return Err(Error::Invalid);
        }
        // The capacity excludes the guard's extra byte per entry.
        capacity_bytes = guarded_bytes.saturating_sub(1);
    }
    check::lineage(fixture)?;
    debug_assert!(fixture.sources.len() <= 64);
    debug_assert!(fixture.caches.is_empty());
    let mut encoded = EncodedFixture {
        bytes: Vec::with_capacity(capacity_bytes),
    };
    encoded.bytes.extend_from_slice(b"NS-ZOOM-TRACKED-V1\n");
    encoded.bytes.extend_from_slice(
        &u16::try_from(fixture.sources.len())
            .map_err(|_| Error::Invalid)?
            .to_le_bytes(),
    );
    encoded.bytes.extend_from_slice(&0_u16.to_le_bytes());
    for source in fixture.sources {
        encoded.append_entry(source)?;
    }
    encoded.append_entry(&fixture.summary)?;
    encoded.append_entry(&fixture.manifest)?;
    Ok(encoded.bytes)
}

/// Publish one approved fixture through an injected, already opened directory.
///
/// The shell owns the directory capability; no default root or ambient Git
/// worktree is discovered. The initial authority and item facts permit only
/// preparation. An application-owned port must independently observe the
/// exact destination, every item review and the trusted clock just before
/// publication; an expired/revoked/mismatched review has no effect. Externally
/// supplied legal rights are not cryptographically authenticated by this
/// observation. A failed or uncertain publication has no receipt.
pub fn export(
    directory: &std::fs::File,
    leaf: &str,
    fixture: &Fixture<'_>,
    authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    current: &mut impl CurrentExportAuthority,
) -> Result<Receipt, Error> {
    let bytes = approved(fixture, authority)?;
    check::leaf(leaf)?;
    let fixture_identity = identity(&bytes);
    let destination = directory.metadata().map_err(|_| Error::Uncertain)?;
    let mut io = durable_file_publication::shell::LinuxDirectory::from_open_directory(
        directory.try_clone().map_err(|_| Error::Uncertain)?,
    )
    .map_err(|_| Error::Invalid)?;
    let mut name = StageName {
        identity: fixture_identity,
    };
    let request = durable_file_publication::core::PublicationRequest {
        destination_leaf: leaf.to_string(),
        payload_bytes: bytes.len(),
        maximum_payload_bytes: MAX_FIXTURE_BYTES,
        collision_attempt_limit: 1,
        final_mode: 0o600,
        replacement: durable_file_publication::core::ReplacementMode::NoReplace,
        durability: durable_file_publication::core::DurabilityMode::DurabilityRequired,
    };
    let target = ExportTarget {
        directory,
        leaf,
        directory_device: destination.dev(),
        directory_inode: destination.ino(),
        fixture_identity,
        fixture,
    };
    let observation = current.observe(target)?;
    authority::current_export(fixture, authority, &target, observation)?;
    let report =
        durable_file_publication::shell::publish_one_file(&mut io, &mut name, &request, &bytes)
            .map_err(|_| Error::Uncertain)?;
    if report.disposition
        != durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized
    {
        return Err(Error::Uncertain);
    }
    read_back(directory, leaf, &bytes)?;
    debug_assert_eq!(
        report.disposition,
        durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized
    );
    Ok(Receipt {
        fixture_identity,
        adapter: ADAPTER,
    })
}

/// Read the published leaf back without blocking on it. Anything but a regular
/// file holding exactly `bytes` (such as a FIFO renamed over the leaf after
/// publication) leaves the publication uncertain.
fn read_back(directory: &std::fs::File, leaf: &str, bytes: &[u8]) -> Result<(), Error> {
    let descriptor = rustix::fs::openat(
        directory,
        leaf,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| Error::Uncertain)?;
    let published = std::fs::File::from(descriptor);
    if !published
        .metadata()
        .map_err(|_| Error::Uncertain)?
        .is_file()
    {
        return Err(Error::Uncertain);
    }
    let mut readback = Vec::with_capacity(bytes.len());
    published
        .take((MAX_FIXTURE_BYTES as u64).saturating_add(1))
        .read_to_end(&mut readback)
        .map_err(|_| Error::Uncertain)?;
    if readback != bytes {
        return Err(Error::Uncertain);
    }
    debug_assert_eq!(readback.len(), bytes.len());
    Ok(())
}

struct StageName {
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl durable_file_publication::shell::StageNameSource for StageName {
    fn next_stage_leaf(&mut self) -> String {
        format!(
            ".{}.stage",
            blake3::Hash::from_bytes(self.identity.digest_bytes()).to_hex()
        )
    }
}

#[cfg(test)]
mod tests;
