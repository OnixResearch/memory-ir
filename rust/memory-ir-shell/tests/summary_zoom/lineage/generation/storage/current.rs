use neural_stream_memory_ir_shell::summary_zoom::storage::CurrentExportAuthority;
use std::os::unix::fs::MetadataExt;

/// A test-owned independent record, never a production legal rights source.
pub(super) struct ReviewAdapter {
    directory_device: u64,
    directory_inode: u64,
    leaf: String,
    fixture_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    current_time: i64,
    sources: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
    summary: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    manifest: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    pub(super) observations_count: usize,
}

impl ReviewAdapter {
    pub(super) fn new(
        directory: &std::fs::File,
        leaf: &str,
        fixture: &neural_stream_memory_ir_shell::summary_zoom::storage::Fixture<'_>,
    ) -> Result<Self, &'static str> {
        let metadata = directory
            .metadata()
            .map_err(|_| "read directory identity")?;
        // Frozen bytes were produced by the real synthetic fixture exporter.
        // This pinned digest does not attest externally asserted legal rights.
        let digest = blake3::Hash::from_hex(
            "3d1305f853d29065415a91239caf83fd6c7a664ace6cf142336f5b17ee59aa0f",
        )
        .map_err(|_| "decode reviewed synthetic fixture identity")?;
        Ok(Self {
            directory_device: metadata.dev(),
            directory_inode: metadata.ino(),
            leaf: leaf.to_string(),
            fixture_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *digest.as_bytes(),
            ),
            authority: super::fixture::authority(),
            current_time: 110,
            sources: fixture.sources.iter().map(|entry| entry.facts).collect(),
            summary: fixture.summary.facts,
            manifest: fixture.manifest.facts,
            observations_count: 0,
        })
    }

    fn has_matching_directory(
        &self,
        target: &neural_stream_memory_ir_shell::summary_zoom::storage::ExportTarget<'_, '_>,
    ) -> Result<bool, neural_stream_memory_ir_shell::summary_zoom::storage::Error> {
        let metadata = target
            .directory
            .metadata()
            .map_err(|_| neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied)?;
        if target.directory_device != self.directory_device {
            return Ok(false);
        }
        if target.directory_inode != self.directory_inode {
            return Ok(false);
        }
        if metadata.dev() != self.directory_device {
            return Ok(false);
        }
        Ok(metadata.ino() == self.directory_inode)
    }
}

impl CurrentExportAuthority for ReviewAdapter {
    fn observe(
        &mut self,
        target: neural_stream_memory_ir_shell::summary_zoom::storage::ExportTarget<'_, '_>,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::storage::CurrentExportObservation,
        neural_stream_memory_ir_shell::summary_zoom::storage::Error,
    > {
        self.observations_count = self.observations_count.saturating_add(1);
        if !self.has_matching_directory(&target)? {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        if target.leaf != self.leaf || target.fixture_identity != self.fixture_identity {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        if target.fixture.sources.len() != self.sources.len() {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        if !target
            .fixture
            .sources
            .iter()
            .zip(&self.sources)
            .all(|(supplied, observed)| {
                supplied.facts.content_identity == observed.content_identity
                    && supplied.facts.review_identity == observed.review_identity
            })
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        if target.fixture.summary.facts.content_identity != self.summary.content_identity
            || target.fixture.summary.facts.review_identity != self.summary.review_identity
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        if target.fixture.manifest.facts.content_identity != self.manifest.content_identity
            || target.fixture.manifest.facts.review_identity != self.manifest.review_identity
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied);
        }
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::storage::CurrentExportObservation {
                directory_device: self.directory_device,
                directory_inode: self.directory_inode,
                leaf: self.leaf.clone(),
                fixture_identity: self.fixture_identity,
                authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority {
                    current_time: self.current_time,
                    ..self.authority
                },
                sources: self.sources.clone(),
                summary: self.summary,
                manifest: self.manifest,
            },
        )
    }
}

// Storage control: revoked or expired reviews after preparation deny export.
#[test]
fn revoked_or_expired_review_after_preparation_never_publishes() -> Result<(), &'static str> {
    super::fixture::with_generated_summary(|fixture| {
        let (path, directory) = super::fixture::root()?;
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::storage::decide(
                fixture.sources.iter().map(|entry| &entry.facts),
                [&fixture.summary.facts, &fixture.manifest.facts],
                super::fixture::authority(),
            ),
            neural_stream_memory_ir_core::summary_zoom::storage::Decision::TrackApproved
        );
        type RevocationCase = (&'static str, fn(&mut ReviewAdapter));
        let revocations: [RevocationCase; 9] = [
            ("expired", |review| review.current_time = 200),
            ("export-revoked", |review| {
                review.authority.can_export = false
            }),
            ("source-withdrawn", |review| {
                review.sources[0].current =
                    neural_stream_memory_ir_core::summary_zoom::storage::Retention::Withdrawn;
            }),
            ("rights-unknown", |review| {
                review.summary.rights =
                    neural_stream_memory_ir_core::summary_zoom::storage::Rights::Unknown;
            }),
            ("manifest-purge", |review| {
                review.manifest.is_purge_eligible = true
            }),
            ("manifest-review", |review| {
                review.manifest.review_identity = super::super::super::support::id(203);
            }),
            ("policy-review", |review| {
                review.authority.policy_identity = super::super::super::support::id(204);
            }),
            ("decision-review", |review| {
                review.authority.decision_identity = super::super::super::support::id(205);
            }),
            ("not-current", |review| review.authority.is_current = false),
        ];
        for (case, revoke) in revocations {
            let leaf = format!("revoked-{case}.fixture");
            let mut review = ReviewAdapter::new(&directory, &leaf, fixture)?;
            revoke(&mut review);
            assert!(matches!(
                neural_stream_memory_ir_shell::summary_zoom::storage::export(
                    &directory,
                    &leaf,
                    fixture,
                    super::fixture::authority(),
                    &mut review
                ),
                Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied)
            ));
            assert_eq!(review.observations_count, 1);
            assert!(!path.join(leaf).exists());
        }
        assert_eq!(
            std::fs::read_dir(&path)
                .map_err(|_| "read denied root")?
                .count(),
            0
        );
        std::fs::remove_dir_all(path).map_err(|_| "remove denied root")?;
        Ok(())
    })
}

// Storage control: older reviews and clock rewinds cannot authorize export.
#[test]
fn older_review_observation_or_clock_rewind_cannot_publish() -> Result<(), &'static str> {
    super::fixture::with_generated_summary(|fixture| {
        let (path, directory) = super::fixture::root()?;
        for index in 0..2 {
            let leaf = format!("rollback-{index}.fixture");
            let mut review = ReviewAdapter::new(&directory, &leaf, fixture)?;
            if index == 0 {
                review.authority.observed_at = 99;
            } else {
                review.current_time = 109;
            }
            let previously_valid = neural_stream_memory_ir_core::summary_zoom::storage::Authority {
                current_time: review.current_time,
                ..review.authority
            };
            assert_eq!(
                neural_stream_memory_ir_core::summary_zoom::storage::decide(
                    fixture.sources.iter().map(|entry| &entry.facts),
                    [&fixture.summary.facts, &fixture.manifest.facts],
                    previously_valid,
                ),
                neural_stream_memory_ir_core::summary_zoom::storage::Decision::TrackApproved
            );
            assert!(matches!(
                neural_stream_memory_ir_shell::summary_zoom::storage::export(
                    &directory,
                    &leaf,
                    fixture,
                    super::fixture::authority(),
                    &mut review
                ),
                Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied)
            ));
            assert_eq!(review.observations_count, 1);
            assert!(!path.join(leaf).exists());
        }
        assert_eq!(
            std::fs::read_dir(&path)
                .map_err(|_| "read rollback root")?
                .count(),
            0
        );
        std::fs::remove_dir_all(path).map_err(|_| "remove rollback root")?;
        Ok(())
    })
}

// Storage control: review for one destination cannot authorize another.
#[test]
fn observed_permission_for_another_destination_cannot_publish() -> Result<(), &'static str> {
    super::fixture::with_generated_summary(|fixture| {
        let (path, directory) = super::fixture::root()?;
        let mut review = ReviewAdapter::new(&directory, "reviewed.fixture", fixture)?;
        assert!(matches!(
            neural_stream_memory_ir_shell::summary_zoom::storage::export(
                &directory,
                "other.fixture",
                fixture,
                super::fixture::authority(),
                &mut review
            ),
            Err(neural_stream_memory_ir_shell::summary_zoom::storage::Error::Denied)
        ));
        assert_eq!(review.observations_count, 1);
        assert_eq!(
            std::fs::read_dir(&path)
                .map_err(|_| "read denied root")?
                .count(),
            0
        );
        std::fs::remove_dir_all(path).map_err(|_| "remove denied root")?;
        Ok(())
    })
}
