//! Bounded file-descriptor-relative inventory. Unknown names and stages block
//! local completeness; a complete directory scan never attests other media.

use std::os::fd::AsRawFd;

/// Independently observed current metadata-only grant for this exact source.
pub struct AuditObservation<'a> {
    /// Requested original source byte identity.
    pub source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Freshly authenticated source and derivative byte/review grants in placement order.
    pub grants: &'a [neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant],
    /// Independently observed audit decision, policy and trusted clock.
    pub current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
}

/// Exact original source root selected by the accepted retention request.
pub struct OriginalSource {
    /// Authoritative source artifact.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Original committed source epoch.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Verified immutable source byte identity.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Application-owned trusted audit policy and clock, reconsulted per inventory.
pub trait CurrentAuditAuthority {
    /// Observe every exact source and derivative audit grant without using
    /// request-provided identities, cached caller facts or the directory scan.
    fn observe_audit(
        &mut self,
        source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<AuditObservation<'_>, super::Error>;
}

/// Audit-only metadata for an independently read-back physical copy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyRecord {
    /// Copy category, including canonical manifest and separate receipts.
    pub kind: super::Kind,
    /// Stored artifact, not necessarily the retention root artifact.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact stored bytes' digest.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed identity bound to this exact physical file.
    pub review: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Original committed or source epoch.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// All original source dependencies for this derivative copy.
    pub source_parents: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Concrete relative file identity, not the payload identity.
    pub location: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Physical locations inside one private directory; never a global attestation.
pub struct Inventory {
    /// Bound source, candidate, manifest, receipt and cache records.
    pub copies: Vec<CopyRecord>,
    /// Locations supplied to the accepted retention request by the caller.
    pub locations: Vec<neural_stream_memory_ir_core::retention::LocationInventory>,
    /// Unknown/staged/unreadable concrete leaves visible to the enumerator,
    /// in canonical (location identity) order, not directory listing order.
    pub unknown_locations: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Only confirms this one root was enumerated without unknown leaves.
    pub is_local_enumeration_complete: bool,
}

/// Independently attest the global location universe beyond this vault.
/// Unknown media or failed observations return false/Err, never a caller count.
pub trait GlobalLocationInventoryPort {
    /// Observe complete primary, replica, cache, stage, backup and export scope.
    fn observe_complete(
        &mut self,
        request: &neural_stream_memory_ir_core::retention::Request,
        vault: &Inventory,
    ) -> Result<bool, crate::materialization::PortFailure>;
}

fn unknown(
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    location: neural_stream_memory_ir_contracts_core::ContentIdentity,
    observed: &mut Inventory,
) {
    observed.unknown_locations.push(location);
    observed
        .locations
        .push(neural_stream_memory_ir_core::retention::LocationInventory {
            class: neural_stream_memory_ir_core::retention::LocationClass::Queue,
            location_identity: location,
            content_identity: source,
            observed: false,
        });
}

fn reviewed_copy(
    copy: &super::disk::Copy,
    placement: &super::Placement,
) -> Result<(), super::Error> {
    let item = placement.item(copy.kind, copy.content)?;
    let is_review_matching = item.review_identity == copy.review;
    let is_source_matching = copy.kind == super::Kind::Source
        || (copy.source_parents.len() == placement.sources.len()
            && copy.source_parents.iter().all(|parent| {
                placement
                    .sources
                    .iter()
                    .any(|item| item.content_identity == *parent)
            }));
    if !is_review_matching || !is_source_matching {
        return Err(super::Error::Unavailable);
    }
    Ok(())
}

/// Reauthenticate each source independently of the full-lineage inspection.
pub(super) fn verified_source_bytes<'a, Host: super::super::SourcePort>(
    host: &'a mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    record: &neural_stream_memory_ir_query_core::query::Record,
    placement: &super::Placement,
) -> Result<super::super::SourceObservation<'a>, super::Error> {
    let observed =
        super::super::SourcePort::read_source(host, plan, record, super::MAX_COPY_BYTES as u32)
            .map_err(|_| super::Error::Unavailable)?;
    let is_exact_source =
        observed.epoch == plan.epoch && observed.content_identity == record.content_identity;
    let is_exact_bytes = observed.bytes.len() <= super::MAX_COPY_BYTES
        && super::disk::digest(observed.bytes) == record.content_identity;
    if !is_exact_source || !is_exact_bytes {
        return Err(super::Error::Unavailable);
    }
    placement.item(super::Kind::Source, observed.content_identity)?;
    Ok(observed)
}

pub(super) struct SourcePublication<'a> {
    pub(super) plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub(super) page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub(super) epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) placement: &'a super::Placement,
    pub(super) current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
}

/// Publish each independently reverified original source after its own grant.
pub(super) fn publish_source_streams<Host: super::super::SourcePort>(
    store: &mut super::GovernedStore,
    host: &mut Host,
    request: SourcePublication<'_>,
    authority: &mut impl super::CurrentWriteAuthority,
) -> Result<Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>, super::Error> {
    let mut locations = Vec::with_capacity(request.page.records.len());
    for record in &request.page.records {
        let observed = verified_source_bytes(host, request.plan, record, request.placement)?;
        locations.push(
            store.publish_authorized(
                super::writer::CopyToPublish {
                    kind: super::Kind::Source,
                    artifact: &record.artifact_id,
                    epoch: request.epoch,
                    item: request
                        .placement
                        .item(super::Kind::Source, record.content_identity)?,
                    parents: &[],
                    bytes: observed.bytes,
                },
                request.placement,
                request.current,
                authority,
            )?,
        );
    }
    debug_assert_eq!(locations.len(), request.page.records.len());
    debug_assert!(request.placement.sources.len() <= 64);
    Ok(locations)
}

fn record_leaf(
    directory: &std::fs::File,
    name: &str,
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    reviewed: Option<&super::Placement>,
    observed: &mut Inventory,
) -> Result<(), super::Error> {
    match super::disk::read_named(directory, name) {
        Ok(copy) => {
            if copy.content != source && !copy.source_parents.contains(&source) {
                return Ok(());
            }
            if reviewed.is_some_and(|placement| reviewed_copy(&copy, placement).is_err()) {
                return Err(super::Error::Unavailable);
            }
            let class = if copy.kind == super::Kind::Cache {
                neural_stream_memory_ir_core::retention::LocationClass::Cache
            } else {
                neural_stream_memory_ir_core::retention::LocationClass::Replica
            };
            let next_copy_count = observed
                .copies
                .len()
                .checked_add(1)
                .ok_or(super::Error::Unavailable)?;
            let next_location_count = observed
                .locations
                .len()
                .checked_add(1)
                .ok_or(super::Error::Unavailable)?;
            if next_copy_count > super::MAX_COPIES || next_location_count > super::MAX_COPIES {
                return Err(super::Error::Unavailable);
            }
            observed
                .locations
                .push(neural_stream_memory_ir_core::retention::LocationInventory {
                    class,
                    location_identity: copy.location,
                    content_identity: copy.content,
                    observed: true,
                });
            // Files written before parents were stored sorted keep their
            // writer's order; the record lists the parent set canonically.
            let mut source_parents = copy.source_parents;
            source_parents.sort_unstable();
            observed.copies.push(CopyRecord {
                kind: copy.kind,
                artifact: copy.artifact,
                content: copy.content,
                review: copy.review,
                epoch: copy.epoch,
                source_parents,
                location: copy.location,
            });
            debug_assert!(observed.copies.len() <= super::MAX_COPIES);
            debug_assert!(observed.locations.len() <= super::MAX_COPIES);
        }
        Err(_) => {
            // The bound counts recorded entries only: a skipped copy of
            // another source never uses it up, wherever it is listed.
            if observed
                .copies
                .len()
                .saturating_add(observed.unknown_locations.len())
                >= super::MAX_COPIES
            {
                return Err(super::Error::Unavailable);
            }
            // An unknown leaf could contain this source. Do not guess its
            // payload identity or assert that another copy is absent.
            unknown(source, super::disk::location(name), observed);
        }
    }
    Ok(())
}

pub(super) fn scan(
    directory: &std::fs::File,
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    reviewed: Option<&super::Placement>,
) -> Result<Inventory, super::Error> {
    let directory_path = format!("/proc/self/fd/{}", directory.as_raw_fd());
    let listing = std::fs::read_dir(directory_path).map_err(|_| super::Error::Uncertain)?;
    let mut observed = Inventory {
        copies: Vec::new(),
        locations: Vec::new(),
        unknown_locations: Vec::new(),
        is_local_enumeration_complete: false,
    };
    for entry in listing {
        let entry = entry.map_err(|_| super::Error::Uncertain)?;
        let filename = entry.file_name();
        let name = filename.to_str().ok_or(super::Error::Unavailable)?;
        record_leaf(directory, name, source, reviewed, &mut observed)?;
    }
    observed
        .copies
        .sort_by_key(|copy| copy.location.digest_bytes());
    observed
        .locations
        .sort_by_key(|copy| copy.location_identity.digest_bytes());
    observed.unknown_locations.sort_unstable();
    observed.is_local_enumeration_complete = observed.unknown_locations.is_empty()
        && reviewed.is_none_or(|placement| {
            placement.derived.iter().all(|item| {
                observed
                    .copies
                    .iter()
                    .any(|copy| copy.content == item.content_identity)
            })
        })
        && observed
            .copies
            .iter()
            .any(|copy| copy.kind == super::Kind::Source && copy.content == source);
    debug_assert!(observed.copies.len() <= super::MAX_COPIES);
    debug_assert!(observed.unknown_locations.len() <= super::MAX_COPIES);
    Ok(observed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;

    fn identity(byte: u8) -> Identity {
        Identity::from_digest([byte; 32])
    }

    fn digest(bytes: &[u8]) -> Identity {
        super::super::disk::digest(bytes)
    }

    fn authority() -> neural_stream_memory_ir_core::summary_zoom::storage::Authority {
        neural_stream_memory_ir_core::summary_zoom::storage::Authority {
            decision_identity: identity(80),
            policy_identity: identity(81),
            observed_at: 100,
            valid_until: 200,
            current_time: 110,
            is_current: true,
            can_store: true,
            can_export: false,
            can_audit: true,
        }
    }

    fn item(
        content_identity: Identity,
        is_source: bool,
        review_identity: Identity,
    ) -> neural_stream_memory_ir_core::summary_zoom::storage::Item {
        neural_stream_memory_ir_core::summary_zoom::storage::Item {
            content_identity,
            review_identity,
            rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
            status: if is_source {
                neural_stream_memory_ir_core::summary_zoom::storage::Status::SourceCurrent
            } else {
                neural_stream_memory_ir_core::summary_zoom::storage::Status::DerivedCurrent
            },
            sensitivity:
                neural_stream_memory_ir_core::summary_zoom::storage::Sensitivity::Restricted,
            is_purge_eligible: true,
            is_use_reviewed: true,
            recorded: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
            current: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
        }
    }

    fn placement(
        sources: Vec<Identity>,
        derived: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
        source_review: Identity,
    ) -> super::super::Placement {
        super::super::Placement::new(
            sources
                .into_iter()
                .map(|identity| item(identity, true, source_review))
                .collect(),
            derived,
            authority(),
        )
        .expect("valid test placement")
    }

    fn disk_copy(
        kind: super::super::Kind,
        content: Identity,
        review: Identity,
        source_parents: Vec<Identity>,
    ) -> super::super::disk::Copy {
        super::super::disk::Copy {
            kind,
            artifact: neural_stream_memory_ir_contracts_core::ArtifactId::parse("test-copy")
                .expect("valid test artifact"),
            epoch: identity(82),
            content,
            review,
            source_parents,
            location: identity(83),
            bytes: b"test bytes".to_vec(),
        }
    }

    struct TempRoot(std::path::PathBuf);

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp_root() -> TempRoot {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        for _ in 0..64 {
            let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::path::Path::new("/tmp").join(format!(
                "ns-summary-custody-{}-{unique}",
                std::process::id()
            ));
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            match builder.create(&path) {
                Ok(()) => return TempRoot(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("private test root creation failed: {error}"),
            }
        }
        panic!("private test root collision limit")
    }

    fn write_cache(
        root: &std::path::Path,
        source: Identity,
        name: &str,
        bytes: &[u8],
        review: Identity,
    ) {
        write_copy(
            root,
            super::super::Kind::Cache,
            name,
            bytes,
            review,
            &[source],
        );
    }

    /// Write one valid copy file whose header lists `parents` in exactly the
    /// given order, as files written before the sorted header did.
    fn write_copy(
        root: &std::path::Path,
        kind: super::super::Kind,
        name: &str,
        bytes: &[u8],
        review: Identity,
        parents: &[Identity],
    ) {
        let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .expect("valid test artifact");
        let epoch = identity(82);
        let content = digest(bytes);
        let locator = super::super::disk::Locator {
            kind,
            artifact: &artifact,
            epoch,
            content,
            review,
            parents,
        };
        let leaf = super::super::disk::leaf(locator).expect("valid test leaf");
        let header = serde_json::to_vec(&super::super::writer::Wire {
            version: 1,
            kind,
            artifact: artifact.as_str().to_string(),
            epoch: epoch.digest_bytes(),
            content: content.digest_bytes(),
            review: review.digest_bytes(),
            source_parents: parents.iter().map(|parent| parent.digest_bytes()).collect(),
        })
        .expect("test header encoding");
        let mut file = Vec::with_capacity(4 + header.len() + bytes.len());
        file.extend_from_slice(
            &u32::try_from(header.len())
                .expect("test header bound")
                .to_le_bytes(),
        );
        file.extend_from_slice(&header);
        file.extend_from_slice(bytes);
        let path = root.join(leaf);
        std::fs::write(&path, file).expect("test copy write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .expect("test copy permissions");
    }

    fn scan_root(
        root: &std::path::Path,
        source: Identity,
        reviewed: Option<&super::super::Placement>,
    ) -> Result<Inventory, super::super::Error> {
        let directory = std::fs::File::open(root).expect("test directory open");
        scan(&directory, source, reviewed)
    }

    fn plan(
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> neural_stream_memory_ir_query_core::query::Plan {
        let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "scope",
            "test-scope",
        )
        .expect("valid test scope");
        neural_stream_memory_ir_query_core::query::Plan {
            repository_identity: identity(84),
            epoch,
            principal_identity: identity(85),
            authority_decision_identity: identity(86),
            filters: neural_stream_memory_ir_query_core::query::Filters {
                identity: identity(87),
                families: vec![
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                ],
                scope: scope.clone(),
                valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                    from: Some(0),
                    until: Some(100),
                },
                statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
                sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
            },
            bounds: neural_stream_memory_ir_query_core::query::Bounds {
                page_items: 1,
                total_items: 1,
            },
            policy_identity: identity(88),
            ordering_identity: identity(89),
            continuation: None,
            max_scan_items: 1,
        }
    }

    fn record(content: Identity) -> neural_stream_memory_ir_query_core::query::Record {
        neural_stream_memory_ir_query_core::query::Record {
            artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-test")
                .expect("valid source artifact"),
            content_identity: content,
            family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "scope",
                "test-scope",
            )
            .expect("valid test scope"),
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(0),
                until: Some(100),
            },
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            available_fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
        }
    }

    struct SourceReader {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        content_identity: Identity,
        bytes: Vec<u8>,
    }

    impl crate::summary_zoom::invalidation::GraphPort for SourceReader {
        fn read_graph(
            &mut self,
            _plan: &neural_stream_memory_ir_query_core::query::Plan,
        ) -> Result<
            neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
            crate::summary_zoom::lineage::Error,
        > {
            Err(crate::summary_zoom::lineage::Error::Unavailable)
        }
    }

    impl crate::summary_zoom::SourcePort for SourceReader {
        fn read_source<'a>(
            &'a mut self,
            _plan: &neural_stream_memory_ir_query_core::query::Plan,
            _record: &neural_stream_memory_ir_query_core::query::Record,
            _max_bytes: u32,
        ) -> Result<crate::summary_zoom::SourceObservation<'a>, crate::summary_zoom::lineage::Error>
        {
            Ok(crate::summary_zoom::SourceObservation {
                epoch: self.epoch,
                content_identity: self.content_identity,
                bytes: &self.bytes,
            })
        }
    }

    fn source_reader(
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        content_identity: Identity,
        bytes: &[u8],
    ) -> SourceReader {
        SourceReader {
            epoch,
            content_identity,
            bytes: bytes.to_vec(),
        }
    }

    // Each reviewed copy needs both exact review identity and complete source parents.
    #[test]
    fn reviewed_copy_rejects_review_and_source_parent_mismatches() {
        let source = identity(1);
        let content = identity(2);
        let review = identity(3);
        let placement = placement(
            vec![source],
            vec![item(content, false, review)],
            identity(4),
        );
        assert!(matches!(
            reviewed_copy(
                &disk_copy(
                    super::super::Kind::Cache,
                    content,
                    identity(5),
                    vec![source],
                ),
                &placement,
            ),
            Err(super::super::Error::Unavailable)
        ));
        assert!(matches!(
            reviewed_copy(
                &disk_copy(
                    super::super::Kind::Cache,
                    content,
                    review,
                    vec![identity(6)],
                ),
                &placement,
            ),
            Err(super::super::Error::Unavailable)
        ));
    }

    // A review or source-parent mismatch from the on-disk header must propagate as unavailable.
    #[test]
    fn scan_propagates_reviewed_copy_rejection() {
        let root = temp_root();
        let source = identity(7);
        let content_bytes = b"reviewed cache bytes";
        let content = digest(content_bytes);
        let expected_review = identity(8);
        let placement = placement(
            vec![source],
            vec![item(content, false, expected_review)],
            identity(9),
        );
        write_cache(
            &root.0,
            source,
            "cache-review-mismatch",
            content_bytes,
            identity(10),
        );
        assert!(matches!(
            scan_root(&root.0, source, Some(&placement)),
            Err(super::super::Error::Unavailable)
        ));
    }

    // Source bytes must bind the exact requested epoch and record identity.
    #[test]
    fn source_read_rejects_epoch_and_identity_mismatches() {
        let expected_epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(11));
        let expected_bytes = b"exact source";
        let content = digest(expected_bytes);
        let record = record(content);
        let valid_placement = placement(
            vec![content],
            vec![item(identity(12), false, identity(13))],
            identity(14),
        );
        let plan = plan(expected_epoch);
        let mut wrong_epoch = source_reader(
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(15)),
            content,
            expected_bytes,
        );
        assert!(matches!(
            verified_source_bytes(&mut wrong_epoch, &plan, &record, &valid_placement),
            Err(super::super::Error::Unavailable)
        ));
        let wrong_observed_identity = identity(16);
        let wrong_identity_placement = placement(
            vec![wrong_observed_identity],
            vec![item(identity(17), false, identity(18))],
            identity(19),
        );
        let mut wrong_identity =
            source_reader(expected_epoch, wrong_observed_identity, expected_bytes);
        assert!(matches!(
            verified_source_bytes(
                &mut wrong_identity,
                &plan,
                &record,
                &wrong_identity_placement,
            ),
            Err(super::super::Error::Unavailable)
        ));
    }

    // Source readback must be bounded and its bytes must hash to the queried identity.
    #[test]
    fn source_read_rejects_oversize_and_digest_mismatch() {
        let epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(17));
        let large_bytes = vec![b'x'; super::super::MAX_COPY_BYTES + 1];
        let large_identity = digest(&large_bytes);
        let large_record = record(large_identity);
        let large_placement = placement(
            vec![large_identity],
            vec![item(identity(18), false, identity(19))],
            identity(20),
        );
        let mut too_large = source_reader(epoch, large_identity, &large_bytes);
        assert!(matches!(
            verified_source_bytes(
                &mut too_large,
                &plan(epoch),
                &large_record,
                &large_placement,
            ),
            Err(super::super::Error::Unavailable)
        ));
        let bytes = b"different source bytes";
        let expected = digest(b"queried source bytes");
        let record = record(expected);
        let placement = placement(
            vec![expected],
            vec![item(identity(21), false, identity(22))],
            identity(23),
        );
        let mut wrong_digest = source_reader(epoch, expected, bytes);
        assert!(matches!(
            verified_source_bytes(&mut wrong_digest, &plan(epoch), &record, &placement),
            Err(super::super::Error::Unavailable)
        ));
    }

    // A source stream without an exact reviewed placement item is not readable for custody.
    #[test]
    fn source_read_requires_a_reviewed_source_item() {
        let epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(24));
        let bytes = b"correct source";
        let content = digest(bytes);
        let record = record(content);
        let placement = placement(
            vec![identity(25)],
            vec![item(identity(26), false, identity(27))],
            identity(28),
        );
        let mut reader = source_reader(epoch, content, bytes);
        assert!(matches!(
            verified_source_bytes(&mut reader, &plan(epoch), &record, &placement),
            Err(super::super::Error::Unavailable)
        ));
    }

    // The exact physical copy capacity remains available without an off-by-one rejection.
    #[test]
    fn scan_accepts_exact_copy_capacity() {
        let root = temp_root();
        let source = identity(29);
        let review = identity(30);
        for index in 0..super::super::MAX_COPIES {
            write_cache(
                &root.0,
                source,
                &format!("cache-{index:03}"),
                format!("cache bytes {index}").as_bytes(),
                review,
            );
        }
        let observed = scan_root(&root.0, source, None).expect("exact capacity inventory");
        assert_eq!(observed.copies.len(), super::super::MAX_COPIES);
        assert_eq!(observed.locations.len(), super::super::MAX_COPIES);
    }

    // Unknown physical leaves consume the same bounded inventory capacity as known copies.
    #[test]
    fn scan_rejects_one_more_than_copy_capacity() {
        let root = temp_root();
        let source = identity(31);
        for index in 0..=super::super::MAX_COPIES {
            std::fs::write(root.0.join(format!("unknown-{index:03}")), b"unknown")
                .expect("unknown leaf fixture");
        }
        assert!(matches!(
            scan_root(&root.0, source, None),
            Err(super::super::Error::Unavailable)
        ));
    }

    // Unknown leaves are reported in canonical location order, never in the
    // order the directory happens to list them.
    #[test]
    fn scan_orders_unknown_locations_canonically() {
        let mut names = ["unknown-a", "unknown-b", "unknown-c"];
        names.sort_by_key(|name| super::super::disk::location(name));
        let expected = names.map(super::super::disk::location).to_vec();
        // Neither creation order below, nor its reverse, is the canonical one.
        for creation in [
            [names[1], names[0], names[2]],
            [names[2], names[0], names[1]],
        ] {
            let root = temp_root();
            for name in creation {
                std::fs::write(root.0.join(name), b"unknown").expect("unknown leaf fixture");
            }
            let observed = scan_root(&root.0, identity(34), None).expect("unknown leaf inventory");
            assert_eq!(observed.unknown_locations, expected);
            assert!(!observed.is_local_enumeration_complete);
        }
    }

    // Inventory records list source parents in canonical order, also for a
    // file written before the writer sorted them into its header.
    #[test]
    fn inventory_lists_parents_of_older_files_in_canonical_order() {
        let source = identity(40);
        let second = identity(41);
        for parents in [[source, second], [second, source]] {
            let root = temp_root();
            write_copy(
                &root.0,
                super::super::Kind::Cache,
                "pair-cache",
                b"pair cache bytes",
                identity(36),
                &parents,
            );
            let observed = scan_root(&root.0, source, None).expect("pair inventory");
            assert_eq!(observed.copies.len(), 1);
            assert_eq!(observed.copies[0].source_parents, [source, second]);
        }
    }

    // The copy bound counts only entries the scan records: a valid copy of
    // another source is skipped wherever the directory lists it, so a vault
    // holding exactly the bound for this source scans complete either way.
    #[test]
    fn scan_bound_counts_only_recorded_entries() {
        let source_bytes = b"bounded source bytes";
        let source = digest(source_bytes);
        let review = identity(36);
        let write_bound = |root: &std::path::Path, caches: usize| {
            write_copy(
                root,
                super::super::Kind::Source,
                "bounded-source",
                source_bytes,
                review,
                &[],
            );
            for index in 0..caches {
                write_copy(
                    root,
                    super::super::Kind::Cache,
                    &format!("cache-{index:03}"),
                    format!("cache bytes {index}").as_bytes(),
                    review,
                    &[source],
                );
            }
        };
        let write_other = |root: &std::path::Path| {
            write_copy(
                root,
                super::super::Kind::Cache,
                "other-cache",
                b"other cache bytes",
                review,
                &[identity(35)],
            );
        };
        // Created first or last, the other source's copy is listed at either
        // end of the directory.
        for is_other_first in [true, false] {
            let root = temp_root();
            if is_other_first {
                write_other(&root.0);
            }
            write_bound(&root.0, super::super::MAX_COPIES - 1);
            if !is_other_first {
                write_other(&root.0);
            }
            let observed = scan_root(&root.0, source, None).expect("inventory at the bound");
            assert_eq!(observed.copies.len(), super::super::MAX_COPIES);
            assert!(observed.unknown_locations.is_empty());
            assert!(observed.is_local_enumeration_complete);
        }
        // An unknown leaf is recorded too, so it counts wherever it is
        // listed: the source copy, 254 caches and one unknown leaf fill the
        // bound exactly, and the leaf keeps the inventory incomplete.
        for is_unknown_first in [true, false] {
            let root = temp_root();
            let write_unknown = |root: &std::path::Path| {
                std::fs::write(root.join("unknown-leaf"), b"unknown")
                    .expect("unknown leaf fixture");
            };
            if is_unknown_first {
                write_unknown(&root.0);
            }
            write_bound(&root.0, super::super::MAX_COPIES - 2);
            if !is_unknown_first {
                write_unknown(&root.0);
            }
            let observed = scan_root(&root.0, source, None).expect("unknown leaf at the bound");
            assert_eq!(observed.copies.len(), super::super::MAX_COPIES - 1);
            assert_eq!(observed.unknown_locations.len(), 1);
            assert!(!observed.is_local_enumeration_complete);
        }
        // Control: one more copy of this source is over the bound.
        let root = temp_root();
        write_bound(&root.0, super::super::MAX_COPIES);
        assert!(matches!(
            scan_root(&root.0, source, None),
            Err(super::super::Error::Unavailable)
        ));
    }

    // A derivative with identical bytes is not proof that the original source copy exists.
    #[test]
    fn derivative_copy_does_not_complete_source_inventory() {
        let root = temp_root();
        let bytes = b"same bytes as source";
        let source = digest(bytes);
        write_cache(&root.0, source, "cache-source-alias", bytes, identity(32));
        let observed = scan_root(&root.0, source, None).expect("source alias inventory");
        assert!(!observed.is_local_enumeration_complete);
    }
}
