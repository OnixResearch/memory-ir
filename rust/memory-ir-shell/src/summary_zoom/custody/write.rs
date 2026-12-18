//! Effect-time permission for every private file, never just for a batch.

use std::io::Write;

struct BoundedReceipt(Vec<u8>);

impl Write for BoundedReceipt {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let next_len_bytes = self
            .0
            .len()
            .checked_add(bytes.len())
            .ok_or_else(|| std::io::Error::other("receipt bound"))?;
        if next_len_bytes > super::MAX_RECEIPT_BYTES {
            return Err(std::io::Error::other("receipt bound"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(super) fn receipt_bytes(receipt: &impl serde::Serialize) -> Result<Vec<u8>, super::Error> {
    let mut writer = BoundedReceipt(Vec::new());
    serde_json::to_writer(&mut writer, receipt).map_err(|_| super::Error::Unavailable)?;
    Ok(writer.0)
}

/// Exact byte, review, epoch and lineage being published at this effect boundary.
pub struct WriteTarget<'a> {
    /// Reviewed physical copy kind.
    pub kind: super::Kind,
    /// Artifact whose bytes this file holds.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Original source or repository commit epoch.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently hashed bytes, not a caller-supplied payload label.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed use/rights record for the exact bytes.
    pub review: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Original source-content dependencies of this derivative.
    pub source_parents: &'a [neural_stream_memory_ir_contracts_core::ContentIdentity],
}

/// Application-owned policy and trusted-clock observation for EACH disk effect.
/// Query the current authority afresh for this exact target; a cached initial
/// authorization or an unbound permission is insufficient.
pub trait CurrentWriteAuthority {
    /// Observe fresh matching policy, decision, use permission and actual time.
    fn observe_write(
        &mut self,
        target: WriteTarget<'_>,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::storage::Authority, super::Error>;
}

/// One reviewed file and its original source parents before publication.
pub(super) struct CopyToPublish<'a> {
    pub(super) kind: super::Kind,
    pub(super) artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(super) epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) item: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    pub(super) parents: &'a [neural_stream_memory_ir_contracts_core::ContentIdentity],
    pub(super) bytes: &'a [u8],
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wire {
    pub(super) version: u8,
    pub(super) kind: super::Kind,
    pub(super) artifact: String,
    pub(super) epoch: [u8; 32],
    pub(super) content: [u8; 32],
    pub(super) review: [u8; 32],
    pub(super) source_parents: Vec<[u8; 32]>,
}

fn encode(copy: &CopyToPublish<'_>) -> Result<Vec<u8>, super::Error> {
    let limit_bytes = if matches!(
        copy.kind,
        super::Kind::AdmissionReceipt | super::Kind::RepositoryReceipt
    ) {
        super::MAX_RECEIPT_BYTES
    } else {
        super::MAX_COPY_BYTES
    };
    if copy.bytes.is_empty() || copy.bytes.len() > limit_bytes || copy.parents.len() > 64 {
        return Err(super::Error::Unavailable);
    }
    let content_identity = super::disk::digest(copy.bytes);
    let is_unique_parent_set = super::disk::unique(copy.parents);
    let is_valid_bytes = content_identity == copy.item.content_identity;
    let is_valid_parents =
        is_unique_parent_set && !copy.parents.iter().any(|id| id.digest_bytes() == [0; 32]);
    // The reader refuses the absent (all-zero) epoch, so writing one would
    // publish a file that no later read, inventory or removal can bind.
    let is_valid_epoch = copy.epoch.digest_bytes() != [0; 32];
    if !is_valid_bytes || !is_valid_parents || !is_valid_epoch {
        return Err(super::Error::Unavailable);
    }
    debug_assert_eq!(content_identity, copy.item.content_identity);
    debug_assert!(is_unique_parent_set);
    // The leaf name hashes the parent set in sorted order; the header stores
    // the same canonical order, so one parent set always gives one file.
    let mut source_parents: Vec<[u8; 32]> =
        copy.parents.iter().map(|id| id.digest_bytes()).collect();
    source_parents.sort_unstable();
    let header = serde_json::to_vec(&Wire {
        version: 1,
        kind: copy.kind,
        artifact: copy.artifact.as_str().to_string(),
        epoch: copy.epoch.digest_bytes(),
        content: copy.item.content_identity.digest_bytes(),
        review: copy.item.review_identity.digest_bytes(),
        source_parents,
    })
    .map_err(|_| super::Error::Unavailable)?;
    if header.len() > super::disk::MAX_HEADER_BYTES {
        return Err(super::Error::Unavailable);
    }
    let file_bytes = 4usize
        .checked_add(header.len())
        .and_then(|length| length.checked_add(copy.bytes.len()))
        .ok_or(super::Error::Unavailable)?;
    let mut file = Vec::with_capacity(file_bytes);
    file.extend_from_slice(
        &u32::try_from(header.len())
            .map_err(|_| super::Error::Unavailable)?
            .to_le_bytes(),
    );
    file.extend_from_slice(&header);
    file.extend_from_slice(copy.bytes);
    Ok(file)
}

impl CopyToPublish<'_> {
    fn locator(&self) -> super::disk::Locator<'_> {
        super::disk::Locator {
            kind: self.kind,
            artifact: self.artifact,
            epoch: self.epoch,
            content: self.item.content_identity,
            review: self.item.review_identity,
            parents: self.parents,
        }
    }
}

fn repair_existing(
    directory: &std::fs::File,
    name: &str,
    locator: super::disk::Locator<'_>,
    bytes: &[u8],
) -> Result<Option<neural_stream_memory_ir_contracts_core::ContentIdentity>, super::Error> {
    let Ok(existing) = super::disk::read_bound(directory, locator) else {
        return Ok(None);
    };
    if existing.bytes != bytes {
        return Err(super::Error::Uncertain);
    }
    debug_assert_eq!(existing.content, locator.content);
    // A matching leaf from an interrupted attempt is not durable merely
    // because it can be read: repair both sync boundaries before returning.
    let descriptor = rustix::fs::openat(
        directory,
        name,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| super::Error::Uncertain)?;
    std::fs::File::from(descriptor)
        .sync_all()
        .map_err(|_| super::Error::Uncertain)?;
    directory.sync_all().map_err(|_| super::Error::Uncertain)?;
    let repaired =
        super::disk::read_bound(directory, locator).map_err(|_| super::Error::Uncertain)?;
    if repaired.bytes != bytes {
        return Err(super::Error::Uncertain);
    }
    debug_assert_eq!(repaired.review, locator.review);
    Ok(Some(repaired.location))
}

struct StageName {
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl durable_file_publication::shell::StageNameSource for StageName {
    fn next_stage_leaf(&mut self) -> String {
        format!(".{}.stage", super::disk::hex(self.content))
    }
}

fn publish_new(
    directory: &std::fs::File,
    name: &str,
    serialized: &[u8],
) -> Result<(), super::Error> {
    let mut io = durable_file_publication::shell::LinuxDirectory::from_open_directory(
        directory.try_clone().map_err(|_| super::Error::Uncertain)?,
    )
    .map_err(|_| super::Error::Unavailable)?;
    let mut stages = StageName {
        content: super::disk::digest(serialized),
    };
    let request = durable_file_publication::core::PublicationRequest {
        destination_leaf: name.to_owned(),
        payload_bytes: serialized.len(),
        maximum_payload_bytes: super::disk::MAX_FILE_BYTES,
        collision_attempt_limit: 1,
        final_mode: 0o600,
        replacement: durable_file_publication::core::ReplacementMode::NoReplace,
        durability: durable_file_publication::core::DurabilityMode::DurabilityRequired,
    };
    let result = durable_file_publication::shell::publish_one_file(
        &mut io,
        &mut stages,
        &request,
        serialized,
    );
    if !result.as_ref().is_ok_and(|report| {
        report.disposition
            == durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized
    }) {
        return Err(super::Error::Uncertain);
    }
    debug_assert!(name.starts_with("copy-"));
    debug_assert!(serialized.len() <= super::disk::MAX_FILE_BYTES);
    Ok(())
}

/// Read back the copy this call just published. The file is durable by now,
/// so every failure leaves its state uncertain; none of them may read as the
/// authorization failure that means nothing was written.
fn read_published(
    directory: &std::fs::File,
    copy: &CopyToPublish<'_>,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    let observed =
        super::disk::read_bound(directory, copy.locator()).map_err(|_| super::Error::Uncertain)?;
    // read_bound bound the parent set; encode wrote it in canonical order,
    // which need not be the order the caller named the parents in.
    let is_exact_copy = observed.source_parents.is_sorted()
        && observed.review == copy.item.review_identity
        && observed.bytes == copy.bytes;
    if !is_exact_copy {
        return Err(super::Error::Uncertain);
    }
    debug_assert_eq!(observed.content, copy.item.content_identity);
    debug_assert_eq!(observed.source_parents.len(), copy.parents.len());
    Ok(observed.location)
}

pub(super) fn publish(
    directory: &std::fs::File,
    copy: CopyToPublish<'_>,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    let locator = copy.locator();
    let name = super::disk::leaf(locator)?;
    let serialized = encode(&copy)?;
    if let Some(existing) = repair_existing(directory, &name, locator, copy.bytes)? {
        return Ok(existing);
    }
    publish_new(directory, &name, &serialized)?;
    read_published(directory, &copy)
}

impl super::GovernedStore {
    pub(super) fn publish_authorized(
        &mut self,
        copy: CopyToPublish<'_>,
        placement: &super::Placement,
        initial: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        authority: &mut impl CurrentWriteAuthority,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
        let observed = authority.observe_write(WriteTarget {
            kind: copy.kind,
            artifact: copy.artifact,
            epoch: copy.epoch,
            content: copy.item.content_identity,
            review: copy.item.review_identity,
            source_parents: copy.parents,
        })?;
        let is_same_decision = observed.decision_identity == initial.decision_identity
            && observed.policy_identity == initial.policy_identity;
        let is_fresh_time = observed.observed_at >= initial.observed_at
            && observed.current_time >= initial.current_time;
        if !is_same_decision || !is_fresh_time || placement.is_current(observed).is_none() {
            return Err(super::Error::Unavailable);
        }
        publish(&self.directory, copy)
    }
}

#[cfg(test)]
mod tests {
    type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
    type Kind = super::super::Kind;
    type Error = super::super::Error;

    fn identity(byte: u8) -> Identity {
        Identity::from_digest([byte; 32])
    }

    fn item(
        content_identity: Identity,
    ) -> neural_stream_memory_ir_core::summary_zoom::storage::Item {
        use neural_stream_memory_ir_core::summary_zoom::storage::{
            Item, Retention, Rights, Sensitivity, Status,
        };

        Item {
            content_identity,
            review_identity: identity(201),
            rights: Rights::Cleared,
            status: Status::DerivedCurrent,
            sensitivity: Sensitivity::Restricted,
            is_purge_eligible: true,
            is_use_reviewed: true,
            recorded: Retention::Allowed,
            current: Retention::Allowed,
        }
    }

    fn artifact() -> neural_stream_memory_ir_contracts_core::ArtifactId {
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("custody-test")
            .expect("valid fixture artifact")
    }

    fn copy<'a>(
        kind: Kind,
        artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
        bytes: &'a [u8],
        parents: &'a [Identity],
    ) -> super::CopyToPublish<'a> {
        super::CopyToPublish {
            kind,
            artifact,
            epoch: identity(202),
            item: item(super::super::disk::digest(bytes)),
            parents,
            bytes,
        }
    }

    struct TempDirectory(std::path::PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            for _ in 0..64 {
                let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "ns-summary-custody-write-{}-{serial}",
                    std::process::id()
                ));
                let mut builder = std::fs::DirBuilder::new();
                std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
                match builder.create(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("create private fixture root: {error}"),
                }
            }
            panic!("private fixture root collisions")
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn wire_header_len(copy: &super::CopyToPublish<'_>) -> usize {
        serde_json::to_vec(&super::Wire {
            version: 1,
            kind: copy.kind,
            artifact: copy.artifact.as_str().to_string(),
            epoch: copy.epoch.digest_bytes(),
            content: copy.item.content_identity.digest_bytes(),
            review: copy.item.review_identity.digest_bytes(),
            source_parents: copy
                .parents
                .iter()
                .map(|parent| parent.digest_bytes())
                .collect(),
        })
        .expect("valid copy header")
        .len()
    }

    /// The file encode would write for `copy`, with its header naming the
    /// source parents in exactly the given order.
    fn file_with_parent_order(copy: &super::CopyToPublish<'_>, parents: &[Identity]) -> Vec<u8> {
        let header = serde_json::to_vec(&super::Wire {
            version: 1,
            kind: copy.kind,
            artifact: copy.artifact.as_str().to_string(),
            epoch: copy.epoch.digest_bytes(),
            content: copy.item.content_identity.digest_bytes(),
            review: copy.item.review_identity.digest_bytes(),
            source_parents: parents.iter().map(|parent| parent.digest_bytes()).collect(),
        })
        .expect("valid copy header");
        let mut file = u32::try_from(header.len())
            .expect("bounded test header")
            .to_le_bytes()
            .to_vec();
        file.extend_from_slice(&header);
        file.extend_from_slice(copy.bytes);
        file
    }

    struct ExactJsonString(usize);

    impl serde::Serialize for ExactJsonString {
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            serializer.serialize_str(&"x".repeat(self.0))
        }
    }

    struct FailingReceipt;

    impl serde::Serialize for FailingReceipt {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: serde::Serializer,
        {
            Err(<S::Error as serde::ser::Error>::custom(
                "deliberate receipt failure",
            ))
        }
    }

    // Storage control: bounded JSON accepts the exact byte limit.
    #[test]
    fn receipt_writer_accepts_exact_serialized_byte_limit() {
        let bytes = super::receipt_bytes(&ExactJsonString(super::super::MAX_RECEIPT_BYTES - 2))
            .expect("exact receipt byte limit");
        assert_eq!(bytes.len(), super::super::MAX_RECEIPT_BYTES);
    }

    // Storage control: failed receipt serialization is never reported as bytes.
    #[test]
    fn receipt_writer_preserves_serialization_failure() {
        assert!(matches!(
            super::receipt_bytes(&FailingReceipt),
            Err(Error::Unavailable)
        ));
    }

    // Storage control: ordinary copies allow four MiB, not one byte more.
    #[test]
    fn encode_enforces_exact_copy_byte_limit() {
        let artifact = artifact();
        let parents = [identity(1)];
        let at_limit = vec![b'x'; 4_194_304];
        let exact = copy(Kind::Cache, &artifact, &at_limit, &parents);
        assert!(super::encode(&exact).is_ok());

        let over_limit = vec![b'x'; 4_194_305];
        let excess = copy(Kind::Cache, &artifact, &over_limit, &parents);
        assert!(matches!(super::encode(&excess), Err(Error::Unavailable)));
    }

    // Storage control: each receipt kind has the smaller exact byte bound.
    #[test]
    fn encode_enforces_receipt_limit_for_both_receipt_kinds() {
        let artifact = artifact();
        let parents = [identity(1)];
        for kind in [Kind::AdmissionReceipt, Kind::RepositoryReceipt] {
            let at_limit = vec![b'r'; super::super::MAX_RECEIPT_BYTES];
            let exact = copy(kind, &artifact, &at_limit, &parents);
            assert!(super::encode(&exact).is_ok());

            let over_limit = vec![b'r'; super::super::MAX_RECEIPT_BYTES + 1];
            let excess = copy(kind, &artifact, &over_limit, &parents);
            assert!(matches!(super::encode(&excess), Err(Error::Unavailable)));
        }
    }

    // Storage control: derivative parent count is capped at 64.
    #[test]
    fn encode_enforces_exact_parent_count_limit() {
        let artifact = artifact();
        let bytes = b"reviewed bytes";
        let at_limit = (1..=64).map(identity).collect::<Vec<_>>();
        let exact = copy(Kind::Cache, &artifact, bytes, &at_limit);
        assert!(super::encode(&exact).is_ok());

        let over_limit = (1..=65).map(identity).collect::<Vec<_>>();
        let excess = copy(Kind::Cache, &artifact, bytes, &over_limit);
        assert!(matches!(super::encode(&excess), Err(Error::Unavailable)));
    }

    // Storage control: empty and oversized payloads return the exact closed error.
    #[test]
    fn encode_rejects_empty_and_oversized_payloads_as_unavailable() {
        let artifact = artifact();
        let parents = [identity(1)];
        let empty = copy(Kind::Cache, &artifact, b"", &parents);
        assert!(matches!(super::encode(&empty), Err(Error::Unavailable)));

        let bytes = vec![b'x'; 4_194_305];
        let oversized = copy(Kind::Cache, &artifact, &bytes, &parents);
        assert!(matches!(super::encode(&oversized), Err(Error::Unavailable)));
    }

    // Storage control: copy bytes must match their independently reviewed digest.
    #[test]
    fn encode_rejects_bytes_with_a_different_reviewed_identity() {
        let artifact = artifact();
        let parents = [identity(1)];
        let mut invalid = copy(Kind::Cache, &artifact, b"actual bytes", &parents);
        invalid.item = item(identity(0));
        assert!(matches!(super::encode(&invalid), Err(Error::Unavailable)));
    }

    // Storage control: parents are unique and cannot use the absent-identity sentinel.
    #[test]
    fn encode_rejects_repeated_and_zero_parent_identities() {
        let artifact = artifact();
        let bytes = b"reviewed bytes";
        let repeated = [identity(2), identity(2)];
        let invalid_repeated = copy(Kind::Cache, &artifact, bytes, &repeated);
        assert!(matches!(
            super::encode(&invalid_repeated),
            Err(Error::Unavailable)
        ));

        let zero = [identity(0)];
        let invalid_zero = copy(Kind::Cache, &artifact, bytes, &zero);
        assert!(matches!(
            super::encode(&invalid_zero),
            Err(Error::Unavailable)
        ));
    }

    // Storage control: no copy kind is encoded under the absent (all-zero)
    // epoch, which the reader refuses; the same copy at a real epoch encodes.
    #[test]
    fn encode_rejects_a_zero_epoch_for_every_kind() {
        let artifact = artifact();
        let bytes = b"reviewed bytes";
        for kind in [
            Kind::Source,
            Kind::Candidate,
            Kind::Manifest,
            Kind::AdmissionReceipt,
            Kind::RepositoryReceipt,
            Kind::Cache,
        ] {
            let parents = if kind == Kind::Source {
                vec![]
            } else {
                vec![identity(1)]
            };
            assert!(super::encode(&copy(kind, &artifact, bytes, &parents)).is_ok());
            let mut zero_epoch = copy(kind, &artifact, bytes, &parents);
            zero_epoch.epoch = identity(0);
            assert!(matches!(
                super::encode(&zero_epoch),
                Err(Error::Unavailable)
            ));
        }
    }

    // Storage control: once a copy is published, a failed readback is
    // uncertain, never the unavailable result that means nothing was written.
    #[test]
    fn failed_readback_after_publication_is_uncertain() {
        let root = TempDirectory::new();
        let directory = std::fs::File::open(&root.0).expect("open fixture directory");
        let artifact = artifact();
        let parents = [identity(1)];
        let bytes = b"reviewed bytes";
        let target = copy(Kind::Cache, &artifact, bytes, &parents);
        // Nothing at the copy's name, as when the file vanished after publication.
        assert!(matches!(
            super::read_published(&directory, &target),
            Err(Error::Uncertain)
        ));
        // Control: the same copy, once published, reads back at its location.
        let location = super::publish(&directory, copy(Kind::Cache, &artifact, bytes, &parents))
            .expect("published copy");
        assert_eq!(
            super::read_published(&directory, &target).ok(),
            Some(location)
        );
        // A second link makes the published file unreadable as private custody.
        let name = super::super::disk::leaf(target.locator()).expect("copy leaf");
        std::fs::hard_link(root.0.join(&name), root.0.join("second-link"))
            .expect("second link to the published copy");
        assert!(matches!(
            super::read_published(&directory, &target),
            Err(Error::Uncertain)
        ));
    }

    // Storage control: the header stores source parents in the canonical
    // order the leaf name hashes, so one parent set always encodes the same.
    #[test]
    fn encode_stores_source_parents_in_canonical_order() {
        let artifact = artifact();
        let bytes = b"reviewed bytes";
        let ascending = [identity(1), identity(2), identity(3)];
        let mixed = [identity(2), identity(3), identity(1)];
        let canonical =
            super::encode(&copy(Kind::Cache, &artifact, bytes, &ascending)).expect("ascending");
        let reordered =
            super::encode(&copy(Kind::Cache, &artifact, bytes, &mixed)).expect("reordered");
        assert_eq!(reordered, canonical);
        assert_eq!(
            canonical,
            file_with_parent_order(&copy(Kind::Cache, &artifact, bytes, &mixed), &ascending)
        );
    }

    // Storage control: a just-published copy reads back only in the canonical
    // parent order encode writes; the same parent set stored in another order
    // is not the file this call wrote.
    #[test]
    fn read_published_requires_the_canonical_parent_order() {
        let root = TempDirectory::new();
        let directory = std::fs::File::open(&root.0).expect("open fixture directory");
        let artifact = artifact();
        let bytes = b"reviewed bytes";
        let parents = [identity(1), identity(2)];
        let target = copy(Kind::Cache, &artifact, bytes, &parents);
        let path = root
            .0
            .join(super::super::disk::leaf(target.locator()).expect("copy leaf"));
        std::fs::write(
            &path,
            file_with_parent_order(&target, &[parents[1], parents[0]]),
        )
        .expect("write reordered copy");
        std::fs::set_permissions(
            &path,
            <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o600),
        )
        .expect("set private copy mode");
        assert!(matches!(
            super::read_published(&directory, &target),
            Err(Error::Uncertain)
        ));
        // Control: the same file with its parents in canonical order reads back.
        std::fs::write(&path, file_with_parent_order(&target, &parents))
            .expect("write canonical copy");
        assert!(super::read_published(&directory, &target).is_ok());
    }

    // Storage control: header size is inclusive at the bound and errors stay unavailable.
    #[test]
    fn encode_enforces_exact_header_size_and_error_variant() {
        let bytes = b"reviewed bytes";
        let parents = [identity(1)];
        let short_artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("x")
            .expect("valid short artifact");
        let base = copy(Kind::Cache, &short_artifact, bytes, &parents);
        let base_len = wire_header_len(&base);
        let boundary = super::super::disk::MAX_HEADER_BYTES;

        let exact_artifact_len = 1 + boundary - base_len;
        let exact_artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(
            "x".repeat(exact_artifact_len),
        )
        .expect("valid boundary artifact");
        let exact = copy(Kind::Cache, &exact_artifact, bytes, &parents);
        assert_eq!(wire_header_len(&exact), boundary);
        assert!(super::encode(&exact).is_ok());

        let over_artifact_len = 1 + (boundary + 1) - base_len;
        let over_artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(
            "x".repeat(over_artifact_len),
        )
        .expect("valid oversized artifact");
        let oversized = copy(Kind::Cache, &over_artifact, bytes, &parents);
        assert_eq!(wire_header_len(&oversized), boundary + 1);
        assert!(matches!(super::encode(&oversized), Err(Error::Unavailable)));
    }
}
