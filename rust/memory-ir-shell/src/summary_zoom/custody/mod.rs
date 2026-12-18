//! Non-Git byte custody for admitted summary lineage, separate from repository authority.
//!
//! Files are private copies, never a new admission or global deletion receipt.
//! Capture follows `lineage::inspect`; each file publication, public direct
//! read and audit call observes current application authority, not a snapshot.

#[path = "capture.rs"]
mod admitted;
#[path = "read.rs"]
mod bridge;
#[path = "inventory.rs"]
mod census;
mod disk;
#[path = "removal.rs"]
mod erasure;
#[path = "write.rs"]
mod writer;

pub use admitted::{Capture, CaptureRequest, persist_from_authorized_read};
pub use bridge::{CurrentReadAuthority, GovernedRead};
pub use census::{
    AuditObservation, CurrentAuditAuthority, GlobalLocationInventoryPort, Inventory, OriginalSource,
};
pub use erasure::{CurrentRemovalAuthority, CurrentRemovalGrant, GovernedRetention};
pub use writer::{CurrentWriteAuthority, WriteTarget};

const MAX_COPY_BYTES: usize = 4_194_304;
const _: () =
    assert!(neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES == 4_194_304);
const MAX_RECEIPT_BYTES: usize = 64 * 1024;
const MAX_COPIES: usize = 256;

/// Coarse failure: neither unauthorized reads nor failed disk effects return IDs.
#[derive(Debug)]
pub enum Error {
    /// The required independent authorization, policy or exact byte binding failed.
    Unavailable,
    /// The directory or published bytes could not be durably read back.
    Uncertain,
}

/// Exact physical copy type; receipt files are bounded, independently hashed copies.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Immutable complete source bytes.
    Source,
    /// Admitted canonical candidate payload.
    Candidate,
    /// Original input-bearing canonical manifest.
    Manifest,
    /// Accepted admission receipt, not a new acceptance.
    AdmissionReceipt,
    /// Repository publication receipt, not a new publication.
    RepositoryReceipt,
    /// Source-linked retrieval or staged derivative byte copy.
    Cache,
}

/// Exact cache artifact, original commit epoch, source lineage and reviewed bytes.
pub struct CacheCopy<'a> {
    /// Derivative cache artifact.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Commit epoch of the candidate that produced these bytes; the absent
    /// (all-zero) identity is refused before any file is written.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// All original source byte identities linked to this copy.
    pub source_parents: &'a [neural_stream_memory_ir_contracts_core::ContentIdentity],
    /// Independently reviewed derivative bytes.
    pub bytes: &'a [u8],
}

/// One exact reviewed stored byte stream requested for independent readback.
pub struct ReadTarget<'a> {
    /// Stored source, candidate, manifest, receipt or cache kind.
    pub kind: Kind,
    /// Stored artifact owning these exact bytes.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Original source or commit epoch.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Expected hash of the stored bytes.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// All independently reviewed facts for this whole source/derived byte batch.
/// Every stored stream, including receipts and a separate cache, needs its own item.
pub struct Placement {
    sources: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
    source_parents: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    derived: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
    authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
}

/// Reviewed metadata scope and live audit adapter for every vault enumeration.
pub struct RetentionAudit<'a, Audit> {
    /// Immutable reviewed source and derivative identities.
    pub placement: &'a Placement,
    /// Independently observed current grants, reconsulted at each boundary.
    pub authority: &'a mut Audit,
}

impl Placement {
    /// Refuse missing derived streams or unreviewed/withdrawn/expired bytes.
    pub fn new(
        sources: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
        derived: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
        authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    ) -> Result<Self, Error> {
        if sources.len() > 64 || derived.len() > MAX_COPIES.saturating_sub(64) {
            return Err(Error::Unavailable);
        }
        let is_repeated_source = sources.iter().enumerate().any(|(index, item)| {
            sources[..index]
                .iter()
                .any(|prior| prior.content_identity == item.content_identity)
        });
        let is_repeated_derived = derived.iter().enumerate().any(|(index, item)| {
            derived[..index]
                .iter()
                .any(|prior| prior.content_identity == item.content_identity)
        });
        if is_repeated_source || is_repeated_derived {
            return Err(Error::Unavailable);
        }
        if neural_stream_memory_ir_core::summary_zoom::storage::decide(
            &sources, &derived, authority,
        ) == neural_stream_memory_ir_core::summary_zoom::storage::Decision::Denied
        {
            return Err(Error::Unavailable);
        }
        let source_parents = sources.iter().map(|item| item.content_identity).collect();
        Ok(Self {
            sources,
            source_parents,
            derived,
            authority,
        })
    }

    fn item(
        &self,
        kind: Kind,
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::storage::Item, Error> {
        let items = if kind == Kind::Source {
            &self.sources
        } else {
            &self.derived
        };
        let mut matching = items
            .iter()
            .copied()
            .filter(|item| item.content_identity == identity);
        let item = matching.next().ok_or(Error::Unavailable)?;
        if matching.next().is_some() {
            return Err(Error::Unavailable);
        }
        Ok(item)
    }

    fn is_current(
        &self,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    ) -> Option<()> {
        let is_exact_identity = current.decision_identity == self.authority.decision_identity
            && current.policy_identity == self.authority.policy_identity;
        is_exact_identity.then_some(())?;
        let is_custody_permitted = current.can_store
            && current.can_audit
            && neural_stream_memory_ir_core::summary_zoom::storage::decide(
                &self.sources,
                &self.derived,
                current,
            ) != neural_stream_memory_ir_core::summary_zoom::storage::Decision::Denied;
        is_custody_permitted.then_some(())
    }
}

/// Privately owned, caller-selected directory capability outside the Git worktree.
/// Never treats its own enumeration as globally complete across other media.
pub struct GovernedStore {
    directory: std::fs::File,
}

impl GovernedStore {
    /// Create or reopen an explicitly chosen private root, disjoint from checkout.
    pub fn open(root: &std::path::Path, checkout: &std::path::Path) -> Result<Self, Error> {
        Ok(Self {
            directory: disk::root::open_private(root, checkout)?,
        })
    }

    /// Exact readback after this call independently observes current use permission.
    /// The caller still needs authoritative query and current admission for use.
    pub fn read_exact(
        &self,
        target: ReadTarget<'_>,
        placement: &Placement,
        authority: &mut impl CurrentReadAuthority,
    ) -> Result<Vec<u8>, Error> {
        let current = authority.observe_read().map_err(|_| Error::Unavailable)?;
        self.read_with_current(target, placement, current)
    }

    /// Called only by the lineage port after its own current observation.
    pub(crate) fn read_with_current(
        &self,
        target: ReadTarget<'_>,
        placement: &Placement,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    ) -> Result<Vec<u8>, Error> {
        if placement.is_current(current).is_none() {
            return Err(Error::Unavailable);
        }
        let item = placement.item(target.kind, target.content)?;
        let parents = if target.kind == Kind::Source {
            &[][..]
        } else {
            placement.source_parents.as_slice()
        };
        let copy = disk::read_bound(
            &self.directory,
            disk::Locator {
                kind: target.kind,
                artifact: target.artifact,
                epoch: target.epoch,
                content: target.content,
                review: item.review_identity,
                parents,
            },
        )?;
        Ok(copy.bytes)
    }

    /// Record a separately reviewed source-linked cache copy after its producer's
    /// authorized read, with no claim that the cache was repository-admitted.
    pub fn persist_cache(
        &mut self,
        copy: CacheCopy<'_>,
        placement: &Placement,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        authority: &mut impl CurrentWriteAuthority,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, Error> {
        let identity = disk::digest(copy.bytes);
        let is_exact_parents = copy.source_parents.len() == placement.sources.len()
            && !copy.source_parents.iter().any(|parent| {
                !placement
                    .sources
                    .iter()
                    .any(|item| item.content_identity == *parent)
            });
        if !is_exact_parents || placement.is_current(current).is_none() {
            return Err(Error::Unavailable);
        }
        let item = placement.item(Kind::Cache, identity)?;
        self.publish_authorized(
            writer::CopyToPublish {
                kind: Kind::Cache,
                artifact: copy.artifact,
                epoch: copy.epoch,
                item,
                parents: copy.source_parents,
                bytes: copy.bytes,
            },
            placement,
            current,
            authority,
        )
    }

    /// Audit-only inventory after an independently observed scoped grant.
    /// The caller must separately attest completeness on other media.
    pub fn inventory_for_source(
        &self,
        source: neural_stream_memory_ir_contracts_core::ContentIdentity,
        placement: &Placement,
        authority: &mut impl CurrentAuditAuthority,
    ) -> Result<Inventory, Error> {
        if !placement
            .sources
            .iter()
            .any(|item| item.content_identity == source)
        {
            return Err(Error::Unavailable);
        }
        let observed = authority.observe_audit(source)?;
        if observed.source != source
            || placement
                .can_audit(observed.current, observed.grants)
                .is_none()
        {
            return Err(Error::Unavailable);
        }
        census::scan(&self.directory, source, Some(placement))
    }
}

#[cfg(test)]
mod placement_tests {
    //! Guards the mutation sweep found unpinned: the placement bounds, the
    //! repeated-identity refusal and the exact one-location-per-identity rule.

    use super::*;
    use neural_stream_memory_ir_core::summary_zoom::storage::{
        Authority, Item, Retention, Rights, Sensitivity, Status,
    };

    fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn item(byte: u8, status: Status) -> Item {
        Item {
            content_identity: identity(byte),
            review_identity: identity(0x51),
            rights: Rights::Synthetic,
            status,
            sensitivity: Sensitivity::Public,
            is_purge_eligible: false,
            is_use_reviewed: true,
            recorded: Retention::Allowed,
            current: Retention::Allowed,
        }
    }

    fn authority() -> Authority {
        Authority {
            decision_identity: identity(0x61),
            policy_identity: identity(0x62),
            observed_at: 10,
            valid_until: 100,
            current_time: 20,
            is_current: true,
            can_store: true,
            can_export: true,
            can_audit: true,
        }
    }

    #[test]
    fn a_placement_is_bounded_and_unique() {
        let sources = vec![item(1, Status::SourceCurrent)];
        let derived = vec![item(2, Status::DerivedCurrent)];
        assert!(Placement::new(sources.clone(), derived.clone(), authority()).is_ok());

        // More than 64 sources, or more than MAX_COPIES - 64 derivatives, is
        // refused rather than truncated.
        let too_many_sources: Vec<_> = (1..=65)
            .map(|byte| item(byte, Status::SourceCurrent))
            .collect();
        assert!(matches!(
            Placement::new(too_many_sources, derived.clone(), authority()),
            Err(Error::Unavailable)
        ));
        // MAX_COPIES is 256, so the derivative bound is 192 unless sources use
        // the other 64 slots; 193 derivatives exceed it.
        let too_many_derived: Vec<_> = (1..=193_u8)
            .map(|byte| item(byte, Status::DerivedCurrent))
            .collect();
        assert!(matches!(
            Placement::new(sources.clone(), too_many_derived, authority()),
            Err(Error::Unavailable)
        ));

        // One content identity may appear once per stream.
        let repeated_source = vec![
            item(1, Status::SourceCurrent),
            item(1, Status::SourceCurrent),
        ];
        assert!(matches!(
            Placement::new(repeated_source, derived.clone(), authority()),
            Err(Error::Unavailable)
        ));
        let repeated_derived = vec![
            item(2, Status::DerivedCurrent),
            item(2, Status::DerivedCurrent),
        ];
        assert!(matches!(
            Placement::new(sources, repeated_derived, authority()),
            Err(Error::Unavailable)
        ));
    }
}
