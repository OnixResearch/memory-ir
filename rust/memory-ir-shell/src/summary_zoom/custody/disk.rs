//! Capability-relative private file publication and independent bounded readback.

use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;

pub(super) mod root;

pub(super) const MAX_HEADER_BYTES: usize = 16 * 1_024;
pub(super) const MAX_FILE_BYTES: usize = super::MAX_COPY_BYTES
    .saturating_add(MAX_HEADER_BYTES)
    .saturating_add(4);

struct CanonicalHeader<'a> {
    expected: &'a [u8],
    consumed: usize,
}

impl Write for CanonicalHeader<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let end = self
            .consumed
            .checked_add(bytes.len())
            .ok_or_else(|| std::io::Error::other("header bound"))?;
        if self.expected.get(self.consumed..end) != Some(bytes) {
            return Err(std::io::Error::other("noncanonical header"));
        }
        self.consumed = end;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(super) fn unique(parents: &[neural_stream_memory_ir_contracts_core::ContentIdentity]) -> bool {
    parents
        .iter()
        .enumerate()
        .all(|(index, id)| !parents[..index].contains(id))
}

pub(super) struct Copy {
    pub(super) kind: super::Kind,
    pub(super) artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(super) epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) review: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) source_parents: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    pub(super) location: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
pub(super) struct Locator<'a> {
    pub(super) kind: super::Kind,
    pub(super) artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(super) epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) review: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) parents: &'a [neural_stream_memory_ir_contracts_core::ContentIdentity],
}

pub(super) fn digest(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub(super) fn hex(
    id: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> impl core::fmt::Display {
    blake3::Hash::from_bytes(id.digest_bytes()).to_hex()
}

pub(super) fn leaf(locator: Locator<'_>) -> Result<String, super::Error> {
    if locator.parents.len() > 64 {
        return Err(super::Error::Unavailable);
    }
    let mut key = blake3::Hasher::new();
    // Unsupported future copy kinds must not reuse an existing on-disk label.
    let kind_tag = (locator.kind == super::Kind::Source)
        .then_some(b"source".as_slice())
        .or_else(|| (locator.kind == super::Kind::Candidate).then_some(b"candidate".as_slice()))
        .or_else(|| (locator.kind == super::Kind::Manifest).then_some(b"manifest".as_slice()))
        .or_else(|| {
            (locator.kind == super::Kind::AdmissionReceipt)
                .then_some(b"admission-receipt".as_slice())
        })
        .or_else(|| {
            (locator.kind == super::Kind::RepositoryReceipt)
                .then_some(b"repository-receipt".as_slice())
        })
        .or_else(|| (locator.kind == super::Kind::Cache).then_some(b"cache".as_slice()))
        .ok_or(super::Error::Unavailable)?;
    key.update(kind_tag);
    let artifact_bytes =
        u64::try_from(locator.artifact.as_str().len()).map_err(|_| super::Error::Unavailable)?;
    key.update(&artifact_bytes.to_le_bytes());
    key.update(locator.artifact.as_str().as_bytes());
    key.update(&locator.epoch.digest_bytes());
    key.update(&locator.content.digest_bytes());
    key.update(&locator.review.digest_bytes());
    debug_assert!(locator.parents.len() <= 64);
    debug_assert!(!locator.artifact.as_str().is_empty());
    key.update(&[u8::try_from(locator.parents.len()).map_err(|_| super::Error::Unavailable)?]);
    let mut ordered = [[0u8; 32]; 64];
    for (slot, parent) in ordered.iter_mut().zip(locator.parents) {
        *slot = parent.digest_bytes();
    }
    ordered[..locator.parents.len()].sort_unstable();
    for parent in &ordered[..locator.parents.len()] {
        key.update(parent);
    }
    Ok(format!(
        "copy-{}-{}.vault",
        hex(locator.content),
        key.finalize().to_hex()
    ))
}

pub(super) fn location(leaf: &str) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    digest(leaf.as_bytes())
}

fn parse_header(data: &[u8]) -> Result<(super::writer::Wire, usize), super::Error> {
    let header = usize::try_from(u32::from_le_bytes(
        data[..4]
            .try_into()
            .map_err(|_| super::Error::Unavailable)?,
    ))
    .map_err(|_| super::Error::Unavailable)?;
    let content_offset_bytes = 4usize
        .checked_add(header)
        .ok_or(super::Error::Unavailable)?;
    if header == 0 || header > MAX_HEADER_BYTES || content_offset_bytes >= data.len() {
        return Err(super::Error::Unavailable);
    }
    let header_bytes = &data[4..content_offset_bytes];
    let wire: super::writer::Wire =
        serde_json::from_slice(header_bytes).map_err(|_| super::Error::Unavailable)?;
    let mut verifier = CanonicalHeader {
        expected: header_bytes,
        consumed: 0,
    };
    if serde_json::to_writer(&mut verifier, &wire).is_err() || verifier.consumed != header {
        return Err(super::Error::Unavailable);
    }
    debug_assert!(header <= MAX_HEADER_BYTES);
    debug_assert_eq!(verifier.consumed, header);
    Ok((wire, content_offset_bytes))
}

pub(super) fn read_named(directory: &std::fs::File, name: &str) -> Result<Copy, super::Error> {
    if !name.starts_with("copy-") || !name.ends_with(".vault") || name.len() > 150 {
        return Err(super::Error::Unavailable);
    }
    let descriptor = rustix::fs::openat(
        directory,
        name,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| super::Error::Unavailable)?;
    let file = std::fs::File::from(descriptor);
    let metadata = file.metadata().map_err(|_| super::Error::Uncertain)?;
    let file_limit_bytes = u64::try_from(MAX_FILE_BYTES).map_err(|_| super::Error::Unavailable)?;
    let is_valid_metadata = metadata.is_file()
        && metadata.mode() & 0o777 == 0o600
        && metadata.nlink() == 1
        && metadata.len() <= file_limit_bytes;
    if !is_valid_metadata {
        return Err(super::Error::Unavailable);
    }
    debug_assert!(is_valid_metadata);
    let file_size_bytes = usize::try_from(metadata.len()).map_err(|_| super::Error::Unavailable)?;
    let mut data = Vec::with_capacity(file_size_bytes);
    file.take(file_limit_bytes.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|_| super::Error::Uncertain)?;
    if data.len() > MAX_FILE_BYTES || data.len() < 5 {
        return Err(super::Error::Unavailable);
    }
    debug_assert!(data.len() <= MAX_FILE_BYTES);
    decode_copy(name, data)
}

fn decode_copy(name: &str, mut data: Vec<u8>) -> Result<Copy, super::Error> {
    let (wire, content_offset_bytes) = parse_header(&data)?;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&wire.artifact)
        .map_err(|_| super::Error::Unavailable)?;
    let epoch = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(wire.epoch);
    let content =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(wire.content);
    let source_parents = wire
        .source_parents
        .iter()
        .map(|id| neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*id))
        .collect::<Vec<_>>();
    let bytes_len = data
        .len()
        .checked_sub(content_offset_bytes)
        .ok_or(super::Error::Unavailable)?;
    data.copy_within(content_offset_bytes.., 0);
    data.truncate(bytes_len);
    let bytes = data;
    let is_valid_header =
        wire.version == 1 && wire.review != [0; 32] && epoch.digest_bytes() != [0; 32];
    let is_valid_parents = source_parents.len() <= 64
        && unique(&source_parents)
        && !source_parents.iter().any(|id| id.digest_bytes() == [0; 32]);
    let is_valid_bytes = !bytes.is_empty()
        && bytes.len() <= super::MAX_COPY_BYTES
        && (!matches!(
            wire.kind,
            super::Kind::AdmissionReceipt | super::Kind::RepositoryReceipt
        ) || bytes.len() <= super::MAX_RECEIPT_BYTES);
    let is_valid_kind = if wire.kind == super::Kind::Source {
        source_parents.is_empty()
    } else {
        !source_parents.is_empty()
    };
    if !is_valid_header || !is_valid_parents {
        return Err(super::Error::Unavailable);
    }
    if !is_valid_bytes || !is_valid_kind {
        return Err(super::Error::Unavailable);
    }
    debug_assert!(is_valid_parents);
    debug_assert!(is_valid_bytes);
    if digest(&bytes) != content {
        return Err(super::Error::Unavailable);
    }
    let locator = Locator {
        kind: wire.kind,
        artifact: &artifact,
        epoch,
        content,
        review: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(wire.review),
        parents: &source_parents,
    };
    if leaf(locator)? != name {
        return Err(super::Error::Unavailable);
    }
    Ok(Copy {
        kind: wire.kind,
        artifact,
        epoch,
        content,
        review: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(wire.review),
        source_parents,
        location: location(name),
        bytes,
    })
}

pub(super) fn read_bound(
    directory: &std::fs::File,
    locator: Locator<'_>,
) -> Result<Copy, super::Error> {
    let copy = read_named(directory, &leaf(locator)?)?;
    let is_valid_identity = copy.kind == locator.kind
        && &copy.artifact == locator.artifact
        && copy.epoch == locator.epoch
        && copy.content == locator.content
        && copy.review == locator.review;
    let is_valid_parents = copy.source_parents.len() == locator.parents.len()
        && !copy
            .source_parents
            .iter()
            .any(|source| !locator.parents.contains(source));
    if !is_valid_identity || !is_valid_parents {
        return Err(super::Error::Unavailable);
    }
    debug_assert!(is_valid_identity);
    debug_assert!(is_valid_parents);
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::super::{Error as CustodyError, Kind};
    use super::Locator;
    use neural_stream_memory_ir_contracts_core::{ArtifactId, ContentIdentity};
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    struct TempDirectory(std::path::PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            for _ in 0..64 {
                let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "ns-summary-custody-disk-{}-{serial}",
                    std::process::id()
                ));
                let mut builder = std::fs::DirBuilder::new();
                builder.mode(0o700);
                match builder.create(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("create private fixture root: {error}"),
                }
            }
            panic!("private fixture root collisions")
        }

        fn directory(&self) -> std::fs::File {
            std::fs::File::open(&self.0).expect("open fixture directory")
        }

        fn write(&self, name: &str, bytes: &[u8], mode: u32) -> std::path::PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, bytes).expect("write fixture file");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
                .expect("set fixture mode");
            path
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct EncodedCopy {
        name: String,
        data: Vec<u8>,
    }

    fn identity(value: u8) -> ContentIdentity {
        let mut digest = [0; 32];
        digest[0] = value;
        ContentIdentity::from_digest(digest)
    }

    fn encode_copy(
        kind: Kind,
        artifact: String,
        version: u8,
        epoch: ContentIdentity,
        review: ContentIdentity,
        parents: &[ContentIdentity],
        bytes: &[u8],
    ) -> EncodedCopy {
        let content = super::digest(bytes);
        let artifact_id = ArtifactId::parse(artifact.clone()).expect("valid artifact identity");
        let wire = super::super::writer::Wire {
            version,
            kind,
            artifact,
            epoch: epoch.digest_bytes(),
            content: content.digest_bytes(),
            review: review.digest_bytes(),
            source_parents: parents.iter().map(|parent| parent.digest_bytes()).collect(),
        };
        let header = serde_json::to_vec(&wire).expect("serialize canonical header");
        let name = super::leaf(Locator {
            kind,
            artifact: &artifact_id,
            epoch,
            content,
            review,
            parents,
        })
        .expect("valid copy leaf");
        let mut data = Vec::with_capacity(4 + header.len() + bytes.len());
        data.extend_from_slice(
            &u32::try_from(header.len())
                .expect("bounded test header")
                .to_le_bytes(),
        );
        data.extend_from_slice(&header);
        data.extend_from_slice(bytes);
        EncodedCopy { name, data }
    }

    fn header_len(data: &[u8]) -> usize {
        usize::try_from(u32::from_le_bytes(
            data[..4].try_into().expect("header length prefix"),
        ))
        .expect("header length")
    }

    fn artifact_with_header_len(
        target: usize,
        kind: Kind,
        epoch: ContentIdentity,
        review: ContentIdentity,
        parents: &[ContentIdentity],
        bytes: &[u8],
    ) -> String {
        let small = encode_copy(kind, "a".to_owned(), 1, epoch, review, parents, bytes);
        let small_len = header_len(&small.data);
        assert!(target >= small_len);
        let artifact = "a".repeat(target - small_len + 1);
        let sized = encode_copy(kind, artifact.clone(), 1, epoch, review, parents, bytes);
        assert_eq!(header_len(&sized.data), target);
        artifact
    }

    fn result_error<T>(result: Result<T, CustodyError>) -> Option<&'static str> {
        result.err().map(|error| match error {
            CustodyError::Unavailable => "unavailable",
            CustodyError::Uncertain => "uncertain",
        })
    }

    fn assert_unavailable<T>(result: Result<T, CustodyError>) {
        assert_eq!(result_error(result), Some("unavailable"));
    }

    // Custody rule: exactly 64 distinct nonzero source parents are accepted.
    #[test]
    fn accepts_exact_parent_limit() {
        let parents = (1..=64).map(identity).collect::<Vec<_>>();
        let bytes = b"candidate";
        let encoded = encode_copy(
            Kind::Candidate,
            "bounded-parent-set".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            bytes,
        );
        let name = encoded.name;
        let copy = super::decode_copy(&name, encoded.data).expect("exact parent limit");
        assert_eq!(copy.source_parents.len(), 64);
        assert_eq!(copy.bytes, bytes);
    }

    // Custody rule: parent ordering does not change the canonical copy leaf.
    #[test]
    fn hashes_parent_sets_in_deterministic_order() {
        let artifact = ArtifactId::parse("ordered-parent-set").expect("artifact");
        let parents = [identity(4), identity(5)];
        let reversed = [parents[1], parents[0]];
        let forward = Locator {
            kind: Kind::Candidate,
            artifact: &artifact,
            epoch: identity(90),
            content: identity(91),
            review: identity(92),
            parents: &parents,
        };
        let backward = Locator {
            parents: &reversed,
            ..forward
        };
        assert_eq!(
            super::leaf(forward).expect("forward parent leaf"),
            super::leaf(backward).expect("reverse parent leaf")
        );
    }

    // Custody rule: copies written before parents were stored in canonical
    // order stay readable; the reader binds the parent set, not its order.
    #[test]
    fn reads_parents_stored_in_caller_order() {
        let parents = [identity(5), identity(4)];
        let encoded = encode_copy(
            Kind::Candidate,
            "caller-ordered-parents".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            b"candidate",
        );
        let copy =
            super::decode_copy(&encoded.name, encoded.data).expect("caller-ordered parent set");
        let mut read = copy.source_parents;
        read.sort_unstable();
        assert_eq!(read, [identity(4), identity(5)]);
    }

    // Custody rule: canonical headers at the inclusive byte limit remain readable.
    #[test]
    fn accepts_header_at_limit() {
        let bytes = b"payload";
        let epoch = identity(90);
        let review = identity(91);
        let artifact = artifact_with_header_len(
            super::MAX_HEADER_BYTES,
            Kind::Source,
            epoch,
            review,
            &[],
            bytes,
        );
        let encoded = encode_copy(Kind::Source, artifact, 1, epoch, review, &[], bytes);
        assert_eq!(header_len(&encoded.data), super::MAX_HEADER_BYTES);
        let directory = TempDirectory::new();
        directory.write(&encoded.name, &encoded.data, 0o600);
        let file = super::read_named(&directory.directory(), &encoded.name)
            .expect("header at inclusive limit");
        assert_eq!(file.bytes.as_slice(), bytes);
    }

    // Custody rule: a canonical header above the byte limit is not accepted.
    #[test]
    fn rejects_oversized_canonical_header() {
        let bytes = b"payload";
        let epoch = identity(90);
        let review = identity(91);
        let artifact = artifact_with_header_len(
            super::MAX_HEADER_BYTES + 1,
            Kind::Source,
            epoch,
            review,
            &[],
            bytes,
        );
        let encoded = encode_copy(Kind::Source, artifact, 1, epoch, review, &[], bytes);
        assert_eq!(header_len(&encoded.data), super::MAX_HEADER_BYTES + 1);
        let directory = TempDirectory::new();
        directory.write(&encoded.name, &encoded.data, 0o600);
        assert_unavailable(super::read_named(&directory.directory(), &encoded.name));
    }

    // Custody rule: only regular private files are accepted as named copies.
    #[test]
    fn rejects_non_regular_named_copy() {
        let bytes = b"payload";
        let encoded = encode_copy(
            Kind::Source,
            "fifo-copy".to_owned(),
            1,
            identity(90),
            identity(91),
            &[],
            bytes,
        );
        let directory = TempDirectory::new();
        rustix::fs::mknodat(
            directory.directory(),
            encoded.name.as_str(),
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            0,
        )
        .expect("create FIFO copy entry");
        let path = directory.0.join(&encoded.name);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("set FIFO mode");
        let _reader = std::fs::File::from(
            rustix::fs::openat(
                directory.directory(),
                encoded.name.as_str(),
                rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NONBLOCK,
                rustix::fs::Mode::empty(),
            )
            .expect("hold FIFO reader"),
        );
        let _writer = std::fs::File::from(
            rustix::fs::openat(
                directory.directory(),
                encoded.name.as_str(),
                rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::NONBLOCK,
                rustix::fs::Mode::empty(),
            )
            .expect("hold FIFO writer"),
        );
        assert_unavailable(super::read_named(&directory.directory(), &encoded.name));
    }

    // Custody rule: a named copy must have mode 0600, not merely readable bytes.
    #[test]
    fn rejects_named_copy_with_non_private_mode() {
        let encoded = encode_copy(
            Kind::Source,
            "wrong-mode".to_owned(),
            1,
            identity(90),
            identity(91),
            &[],
            b"payload",
        );
        let directory = TempDirectory::new();
        directory.write(&encoded.name, &encoded.data, 0o640);
        assert_unavailable(super::read_named(&directory.directory(), &encoded.name));
    }

    // Custody rule: hard-linked copies cannot masquerade as private custody.
    #[test]
    fn rejects_hard_linked_named_copy() {
        let encoded = encode_copy(
            Kind::Source,
            "hard-linked".to_owned(),
            1,
            identity(90),
            identity(91),
            &[],
            b"payload",
        );
        let directory = TempDirectory::new();
        let path = directory.write(&encoded.name, &encoded.data, 0o600);
        std::fs::hard_link(&path, directory.0.join("other-name")).expect("create external link");
        assert_unavailable(super::read_named(&directory.directory(), &encoded.name));
    }

    // Custody rule: files shorter than the four-byte framing prefix fail closed.
    #[test]
    fn rejects_file_shorter_than_header_prefix() {
        let directory = TempDirectory::new();
        directory.write("copy-short.vault", &[1, 2, 3], 0o600);
        assert_unavailable(super::read_named(
            &directory.directory(),
            "copy-short.vault",
        ));
    }

    // Custody rule: the maximum-sized copy fits the inclusive file and payload limits.
    #[test]
    fn accepts_maximal_copy_at_exact_file_limit() {
        let bytes = vec![b'x'; super::super::MAX_COPY_BYTES];
        let epoch = identity(90);
        let review = identity(91);
        let artifact = artifact_with_header_len(
            super::MAX_HEADER_BYTES,
            Kind::Source,
            epoch,
            review,
            &[],
            &bytes,
        );
        let encoded = encode_copy(Kind::Source, artifact, 1, epoch, review, &[], &bytes);
        assert_eq!(header_len(&encoded.data), super::MAX_HEADER_BYTES);
        assert_eq!(encoded.data.len(), super::MAX_FILE_BYTES);
        let directory = TempDirectory::new();
        directory.write(&encoded.name, &encoded.data, 0o600);
        let copy = super::read_named(&directory.directory(), &encoded.name)
            .expect("maximum-sized file remains readable");
        assert_eq!(copy.bytes, bytes);
    }

    // Custody rule: ordinary copies cannot exceed the shared payload bound.
    #[test]
    fn rejects_copy_payload_above_limit() {
        let bytes = vec![b'x'; super::super::MAX_COPY_BYTES + 1];
        let parents = [identity(4)];
        let encoded = encode_copy(
            Kind::Candidate,
            "oversized-payload".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            &bytes,
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: each receipt kind obeys the smaller receipt byte limit.
    #[test]
    fn rejects_receipt_payloads_above_limit() {
        let bytes = vec![b'r'; super::super::MAX_RECEIPT_BYTES + 1];
        let parents = [identity(4)];
        for kind in [Kind::AdmissionReceipt, Kind::RepositoryReceipt] {
            let encoded = encode_copy(
                kind,
                "oversized-receipt".to_owned(),
                1,
                identity(90),
                identity(91),
                &parents,
                &bytes,
            );
            assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
        }
    }

    // Custody rule: a receipt exactly at its inclusive byte limit is valid.
    #[test]
    fn accepts_receipt_payloads_at_limit() {
        let bytes = vec![b'r'; super::super::MAX_RECEIPT_BYTES];
        let parents = [identity(4)];
        for kind in [Kind::AdmissionReceipt, Kind::RepositoryReceipt] {
            let encoded = encode_copy(
                kind,
                "bounded-receipt".to_owned(),
                1,
                identity(90),
                identity(91),
                &parents,
                &bytes,
            );
            let copy = super::decode_copy(&encoded.name, encoded.data)
                .expect("receipt at inclusive limit");
            assert_eq!(copy.bytes.len(), super::super::MAX_RECEIPT_BYTES);
        }
    }

    // Custody rule: only version-one copy headers are accepted.
    #[test]
    fn rejects_unsupported_wire_version() {
        let encoded = encode_copy(
            Kind::Source,
            "wrong-version".to_owned(),
            2,
            identity(90),
            identity(91),
            &[],
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: reviewed copy identities cannot use the all-zero sentinel.
    #[test]
    fn rejects_zero_review_identity() {
        let encoded = encode_copy(
            Kind::Source,
            "zero-review".to_owned(),
            1,
            identity(90),
            identity(0),
            &[],
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: epoch identities cannot use the all-zero sentinel.
    #[test]
    fn rejects_zero_epoch_identity() {
        let encoded = encode_copy(
            Kind::Source,
            "zero-epoch".to_owned(),
            1,
            identity(0),
            identity(91),
            &[],
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: derivative parent identities form a unique set.
    #[test]
    fn rejects_duplicate_parent_identities() {
        let repeated = identity(4);
        let parents = [repeated, repeated];
        let encoded = encode_copy(
            Kind::Candidate,
            "duplicate-parents".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: derivative parent identities cannot contain the absent sentinel.
    #[test]
    fn rejects_zero_parent_identity() {
        let parents = [identity(0)];
        let encoded = encode_copy(
            Kind::Candidate,
            "zero-parent".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: source copies cannot claim derivative source parents.
    #[test]
    fn rejects_source_with_parent_identities() {
        let parents = [identity(4)];
        let encoded = encode_copy(
            Kind::Source,
            "source-with-parent".to_owned(),
            1,
            identity(90),
            identity(91),
            &parents,
            b"payload",
        );
        assert_unavailable(super::decode_copy(&encoded.name, encoded.data));
    }

    // Custody rule: current audit grants cannot silently change the placement policy.
    #[test]
    fn audit_requires_the_placement_policy_identity() {
        use neural_stream_memory_ir_core::summary_zoom::storage;

        let authority = |policy_identity| storage::Authority {
            decision_identity: identity(92),
            policy_identity,
            observed_at: 100,
            valid_until: 200,
            current_time: 110,
            is_current: true,
            can_store: true,
            can_export: false,
            can_audit: true,
        };
        let item = |content_identity, status| storage::Item {
            content_identity,
            review_identity: identity(93),
            rights: storage::Rights::Cleared,
            status,
            sensitivity: storage::Sensitivity::Restricted,
            is_purge_eligible: true,
            is_use_reviewed: true,
            recorded: storage::Retention::Allowed,
            current: storage::Retention::Allowed,
        };
        let stored_authority = authority(identity(40));
        let current_authority = authority(identity(41));
        let source = item(identity(1), storage::Status::SourceCurrent);
        let derived = item(identity(2), storage::Status::DerivedCurrent);
        let placement = super::super::Placement::new(vec![source], vec![derived], stored_authority)
            .expect("reviewed placement");
        let grants = [source, derived].map(|item| storage::AuditGrant {
            content_identity: item.content_identity,
            review_identity: item.review_identity,
            policy_identity: current_authority.policy_identity,
            decision_identity: current_authority.decision_identity,
        });
        assert_eq!(placement.can_audit(current_authority, &grants), None);
    }

    // Custody rule: the payload bytes must hash to the identity the header
    // names, so a tampered or bit-rotted copy is refused rather than read.
    #[test]
    fn rejects_a_payload_the_header_does_not_hash_to() {
        let bytes = b"payload";
        let encoded = encode_copy(
            Kind::Source,
            "tampered-payload".to_owned(),
            1,
            identity(90),
            identity(91),
            &[],
            bytes,
        );
        let header = header_len(&encoded.data);
        let mut tampered = encoded.data;
        tampered[header] ^= 0xFF;
        let directory = TempDirectory::new();
        directory.write(&encoded.name, &tampered, 0o600);
        assert_unavailable(super::read_named(&directory.directory(), &encoded.name));
    }
}
