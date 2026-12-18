//! Only `retention::execute` plans a removal; this adapter applies one exact
//! accepted location, with independently reobserved grant at the unlink.

use crate::retention::{DisablePort, ReceiptPort, RemovalPort, RouteFencePort, WithdrawalPort};

/// Fresh facts observed by a separate authority adapter for this exact request.
pub struct CurrentRemovalGrant {
    /// Entire effect request bound to the authority's actual observation.
    pub request: crate::retention::DeletionRequest,
    /// Independent decision identity, not a cached placement decision.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Time of the authority observation.
    pub observed_at: i64,
    /// Exclusive expiry of this authority.
    pub valid_until: i64,
    /// Independently observed time at this effect boundary.
    pub current_time: i64,
    /// Grant for removing a non-authoritative cache.
    pub can_evict: bool,
    /// Separate grant for physically purging payload copies.
    pub can_purge: bool,
}

/// Must contact the actual policy and clock authority anew for every unlink.
pub trait CurrentRemovalAuthority {
    /// A planned `DeletionRequest` alone carries no current time or permission.
    fn observe_removal(
        &mut self,
        request: &crate::retention::DeletionRequest,
    ) -> Result<CurrentRemovalGrant, crate::materialization::PortFailure>;
}

/// Compose the canonical retention host with private vault removal effects.
/// The accepted retention request must include every vault copy in
/// `required_copies`, all vault `LocationInventory` entries AND an
/// independently observed global `inventory_complete` value; its request
/// identity names those facts, so they are never edited here.
pub struct GovernedRetention<'a, Host, Authority, Audit> {
    store: &'a mut super::GovernedStore,
    host: &'a mut Host,
    authority: &'a mut Authority,
    audit: super::RetentionAudit<'a, Audit>,
    source_artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    source_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    vault_locations: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

impl<'a, Host, Authority, Audit: super::CurrentAuditAuthority>
    GovernedRetention<'a, Host, Authority, Audit>
{
    /// Bind the exact root after independently reviewed source metadata audit.
    pub fn new(
        store: &'a mut super::GovernedStore,
        host: &'a mut Host,
        authority: &'a mut Authority,
        source: super::census::OriginalSource,
        audit: super::RetentionAudit<'a, Audit>,
    ) -> Result<Self, super::Error> {
        // The absent (all-zero) epoch names no committed source: refuse it
        // before the vault is scanned or anything is bound to it.
        if source.epoch.digest_bytes() == [0; 32] {
            return Err(super::Error::Unavailable);
        }
        let inventory =
            store.inventory_for_source(source.content, audit.placement, &mut *audit.authority)?;
        let has_source = inventory.copies.iter().any(|copy| {
            copy.kind == super::Kind::Source
                && copy.artifact == source.artifact
                && copy.epoch == source.epoch
                && copy.content == source.content
        });
        let has_residual = inventory.copies.iter().any(|copy| {
            copy.kind != super::Kind::Source && copy.source_parents.contains(&source.content)
        });
        if !has_source && !has_residual {
            return Err(super::Error::Unavailable);
        }
        let vault_locations = inventory
            .locations
            .iter()
            .map(|copy| copy.location_identity)
            .collect();
        Ok(Self {
            store,
            host,
            authority,
            audit,
            source_artifact: source.artifact,
            source_identity: source.content,
            vault_locations,
        })
    }

    fn inventory(&mut self) -> Result<super::Inventory, super::Error> {
        self.store.inventory_for_source(
            self.source_identity,
            self.audit.placement,
            &mut *self.audit.authority,
        )
    }

    /// Refresh scoped audit before passing any vault identity to an adapter or
    /// entering the accepted retention effect flow. An exact retry of a
    /// recorded request is replayed before this scan, when the run left the
    /// source copy or a derivative of it in the vault (otherwise `new` refuses
    /// the binding). Vault enumeration never edits the request, whose identity
    /// names its facts: a request that leaves out a vault copy or location, or
    /// claims a complete inventory that the scan or the global observation
    /// contradicts, is refused with `ObservationMismatch` before any effect.
    pub fn execute(
        &mut self,
        request: crate::retention::Request,
        completeness: &mut impl super::GlobalLocationInventoryPort,
    ) -> Result<crate::retention::Outcome, crate::retention::Failure>
    where
        Host: RouteFencePort + DisablePort + WithdrawalPort + RemovalPort + ReceiptPort,
        Authority: CurrentRemovalAuthority,
    {
        if request.facts.artifact_id != self.source_artifact
            || request.facts.content_identity != self.source_identity
        {
            return Err(crate::retention::Failure::ObservationMismatch);
        }
        if let Some(outcome) = crate::retention::prior_outcome(self, &request)? {
            return Ok(outcome);
        }
        let observed = self
            .inventory()
            .map_err(|_| crate::retention::Failure::ObservationMismatch)?;
        let is_supplied = observed
            .locations
            .iter()
            .all(|copy| request.facts.locations.contains(copy));
        let is_external = completeness
            .observe_complete(&request.facts, &observed)
            .unwrap_or(false);
        let is_local_complete =
            observed.is_local_enumeration_complete && is_supplied && is_external;
        let is_unnamed_copy = observed
            .copies
            .iter()
            .any(|copy| !request.facts.required_copies.contains(&copy.content));
        let is_unnamed_location = observed.locations.iter().any(|location| {
            !request
                .facts
                .locations
                .iter()
                .any(|row| row.location_identity == location.location_identity)
        });
        let is_unsupported_claim = request.facts.inventory_complete && !is_local_complete;
        if is_unnamed_copy || is_unnamed_location || is_unsupported_claim {
            return Err(crate::retention::Failure::ObservationMismatch);
        }
        crate::retention::execute_new(self, request)
    }
}

impl<Host: RouteFencePort, Authority, Audit> RouteFencePort
    for GovernedRetention<'_, Host, Authority, Audit>
{
    fn fence_routes(
        &mut self,
        subject: &crate::retention::Subject,
    ) -> Result<crate::retention::FenceObservation, crate::materialization::PortFailure> {
        self.host.fence_routes(subject)
    }
}

impl<Host: DisablePort, Authority, Audit> DisablePort
    for GovernedRetention<'_, Host, Authority, Audit>
{
    fn disable_subject(
        &mut self,
        subject: &crate::retention::Subject,
    ) -> Result<crate::retention::DisableObservation, crate::materialization::PortFailure> {
        self.host.disable_subject(subject)
    }
}

impl<Host: WithdrawalPort, Authority, Audit> WithdrawalPort
    for GovernedRetention<'_, Host, Authority, Audit>
{
    fn withdraw_eligibility(
        &mut self,
        request: &crate::retention::WithdrawalRequest,
    ) -> Result<crate::retention::WithdrawalObservation, crate::materialization::PortFailure> {
        self.host.withdraw_eligibility(request)
    }
}

impl<Host: ReceiptPort, Authority, Audit> ReceiptPort
    for GovernedRetention<'_, Host, Authority, Audit>
{
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<crate::retention::Receipt>, crate::materialization::PortFailure> {
        self.host.prior_receipt(idempotency)
    }

    fn record_receipt(
        &mut self,
        receipt: &crate::retention::Receipt,
    ) -> Result<(), crate::materialization::PortFailure> {
        self.host.record_receipt(receipt)
    }
}

fn grant_matches(
    request: &crate::retention::DeletionRequest,
    grant: &CurrentRemovalGrant,
) -> Option<()> {
    let is_current = grant.observed_at <= grant.current_time
        && grant.current_time < grant.valid_until
        && grant.decision_identity.digest_bytes() != [0; 32];
    is_current.then_some(())?;
    let is_authorized = match request.action {
        neural_stream_memory_ir_core::retention::LocationAction::Evict => grant.can_evict,
        neural_stream_memory_ir_core::retention::LocationAction::Purge => {
            grant.can_purge && request.authority_decision == Some(grant.decision_identity)
        }
    };
    is_authorized.then_some(())?;
    (grant.request == *request
        && request
            .authority_decision
            .is_none_or(|id| id == grant.decision_identity))
    .then_some(())
}

impl<Host: RemovalPort, Authority: CurrentRemovalAuthority, Audit: super::CurrentAuditAuthority>
    RemovalPort for GovernedRetention<'_, Host, Authority, Audit>
{
    fn remove_location(
        &mut self,
        request: &crate::retention::DeletionRequest,
    ) -> Result<crate::retention::RemovalObservation, crate::materialization::PortFailure> {
        if request.artifact_id != self.source_artifact {
            return Err(crate::materialization::PortFailure::AuthorityRevoked);
        }
        let inventory = self
            .inventory()
            .map_err(|_| crate::materialization::PortFailure::Unavailable)?;
        let located = inventory.copies.iter().find(|copy| {
            copy.location == request.location_identity
                && copy.content == request.content_identity
                && (copy.content == self.source_identity
                    || copy.source_parents.contains(&self.source_identity))
        });
        let Some(copy) = located else {
            return if self.vault_locations.contains(&request.location_identity) {
                Err(crate::materialization::PortFailure::Unavailable)
            } else {
                self.host.remove_location(request)
            };
        };
        let class = if copy.kind == super::Kind::Cache {
            neural_stream_memory_ir_core::retention::LocationClass::Cache
        } else {
            neural_stream_memory_ir_core::retention::LocationClass::Replica
        };
        if request.location_class != class
            || (request.action == neural_stream_memory_ir_core::retention::LocationAction::Evict
                && copy.kind != super::Kind::Cache)
        {
            return Err(crate::materialization::PortFailure::AuthorityRevoked);
        }
        let locator = super::disk::Locator {
            kind: copy.kind,
            artifact: &copy.artifact,
            epoch: copy.epoch,
            content: copy.content,
            review: copy.review,
            parents: &copy.source_parents,
        };
        let name = super::disk::leaf(locator)
            .map_err(|_| crate::materialization::PortFailure::Unavailable)?;
        super::disk::read_bound(&self.store.directory, locator)
            .map_err(|_| crate::materialization::PortFailure::Unavailable)?;
        let grant = self.authority.observe_removal(request)?;
        if grant_matches(request, &grant).is_none() {
            return Err(crate::materialization::PortFailure::AuthorityRevoked);
        }
        rustix::fs::unlinkat(
            &self.store.directory,
            name.as_str(),
            rustix::fs::AtFlags::empty(),
        )
        .map_err(|_| crate::materialization::PortFailure::Unavailable)?;
        // The copy is unlinked now. Without the directory sync the unlink is
        // not known to be durable, so the outcome is uncertain; an error here
        // would read as though no adapter were bound and nothing had run.
        if self.store.directory.sync_all().is_err() {
            return Ok(vault_observation(
                request,
                crate::retention::DeletionOutcome::Uncertain,
            ));
        }
        if !matches!(
            rustix::fs::statat(
                &self.store.directory,
                name.as_str(),
                rustix::fs::AtFlags::SYMLINK_NOFOLLOW
            ),
            Err(rustix::io::Errno::NOENT)
        ) {
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        Ok(vault_observation(
            request,
            crate::retention::DeletionOutcome::Succeeded,
        ))
    }
}

/// Report one vault removal outcome for the exact requested location.
fn vault_observation(
    request: &crate::retention::DeletionRequest,
    outcome: crate::retention::DeletionOutcome,
) -> crate::retention::RemovalObservation {
    crate::retention::RemovalObservation {
        location_identity: request.location_identity,
        adapter_identity: String::from("summary-zoom-private-vault.v1"),
        outcome,
        record_identity: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    /// A private store root, `.0`, one level below its own private fixture
    /// directory, `.1`. The store's parent is then never an ancestor of the
    /// checkout, wherever the checkout lives; a store root directly under
    /// `/tmp` is refused for a checkout under `/tmp`.
    struct Root(std::path::PathBuf, std::path::PathBuf);

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    fn root() -> Root {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let fixture = std::path::Path::new("/tmp").join(format!(
            "ns-summary-custody-sync-{}-{unique}",
            std::process::id()
        ));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        builder.create(&fixture).expect("private fixture directory");
        let root = Root(fixture.join("store"), fixture);
        builder.create(&root.0).expect("private fixture root");
        root
    }

    const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn artifact(name: &str) -> neural_stream_memory_ir_contracts_core::ArtifactId {
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(name).expect("artifact")
    }

    const fn current_authority() -> neural_stream_memory_ir_core::summary_zoom::storage::Authority {
        neural_stream_memory_ir_core::summary_zoom::storage::Authority {
            decision_identity: id(5),
            policy_identity: id(6),
            observed_at: 10,
            valid_until: 30,
            current_time: 20,
            is_current: true,
            can_store: true,
            can_export: false,
            can_audit: true,
        }
    }

    fn item(
        content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        review_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        kind: super::super::Kind,
    ) -> neural_stream_memory_ir_core::summary_zoom::storage::Item {
        neural_stream_memory_ir_core::summary_zoom::storage::Item {
            content_identity,
            review_identity,
            rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
            status: if kind == super::super::Kind::Source {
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

    struct Writer;

    impl super::super::CurrentWriteAuthority for Writer {
        fn observe_write(
            &mut self,
            _target: super::super::WriteTarget<'_>,
        ) -> Result<
            neural_stream_memory_ir_core::summary_zoom::storage::Authority,
            super::super::Error,
        > {
            Ok(current_authority())
        }
    }

    struct Auditor {
        source: neural_stream_memory_ir_contracts_core::ContentIdentity,
        grants: Vec<neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant>,
    }

    impl super::super::CurrentAuditAuthority for Auditor {
        fn observe_audit(
            &mut self,
            _source: neural_stream_memory_ir_contracts_core::ContentIdentity,
        ) -> Result<super::super::AuditObservation<'_>, super::super::Error> {
            Ok(super::super::AuditObservation {
                source: self.source,
                grants: &self.grants,
                current: current_authority(),
            })
        }
    }

    struct RemovalAuthority;

    impl CurrentRemovalAuthority for RemovalAuthority {
        fn observe_removal(
            &mut self,
            request: &crate::retention::DeletionRequest,
        ) -> Result<CurrentRemovalGrant, crate::materialization::PortFailure> {
            Ok(CurrentRemovalGrant {
                request: request.clone(),
                decision_identity: id(7),
                observed_at: 10,
                valid_until: 30,
                current_time: 20,
                can_evict: true,
                can_purge: true,
            })
        }
    }

    struct External;

    impl RemovalPort for External {
        fn remove_location(
            &mut self,
            _request: &crate::retention::DeletionRequest,
        ) -> Result<crate::retention::RemovalObservation, crate::materialization::PortFailure>
        {
            Err(crate::materialization::PortFailure::Unavailable)
        }
    }

    // A successful unlink is not reported unless its directory sync succeeds. The unlink ran,
    // so a failed sync reports that location's removal as uncertain, not as an unbound adapter.
    #[test]
    fn failed_directory_sync_reports_an_uncertain_removal() {
        let root = root();
        let source = id(1);
        let source_review = id(2);
        let cache_bytes = b"private cache bytes";
        let cache_content = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(cache_bytes).as_bytes(),
        );
        let cache_review = id(3);
        let cache_artifact = artifact("cache-derived");
        let source_artifact = artifact("source-root");
        let placement = super::super::Placement::new(
            vec![item(source, source_review, super::super::Kind::Source)],
            vec![item(cache_content, cache_review, super::super::Kind::Cache)],
            current_authority(),
        )
        .expect("reviewed placement");
        let mut store = super::super::GovernedStore::open(
            &root.0,
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        )
        .expect("private store");
        store
            .persist_cache(
                super::super::CacheCopy {
                    artifact: &cache_artifact,
                    epoch: id(4),
                    source_parents: &[source],
                    bytes: cache_bytes,
                },
                &placement,
                current_authority(),
                &mut Writer,
            )
            .expect("cache publication");
        let mut auditor = Auditor {
            source,
            grants: vec![
                neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant {
                    content_identity: source,
                    review_identity: source_review,
                    policy_identity: id(6),
                    decision_identity: id(5),
                },
                neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant {
                    content_identity: cache_content,
                    review_identity: cache_review,
                    policy_identity: id(6),
                    decision_identity: id(5),
                },
            ],
        };
        let inventory = store
            .inventory_for_source(source, &placement, &mut auditor)
            .expect("cache inventory");
        let cache = inventory
            .copies
            .iter()
            .find(|copy| copy.kind == super::super::Kind::Cache)
            .expect("cache copy");
        let request = crate::retention::DeletionRequest {
            artifact_id: source_artifact.clone(),
            content_identity: cache.content,
            location_identity: cache.location,
            location_class: neural_stream_memory_ir_core::retention::LocationClass::Cache,
            action: neural_stream_memory_ir_core::retention::LocationAction::Evict,
            authority_decision: None,
        };
        let entries = |path: &std::path::Path| {
            std::fs::read_dir(path)
                .expect("private store listing")
                .count()
        };
        let before = entries(&root.0);
        let mut external = External;
        let mut removal_authority = RemovalAuthority;
        let mut handler = GovernedRetention::new(
            &mut store,
            &mut external,
            &mut removal_authority,
            super::super::OriginalSource {
                artifact: source_artifact,
                epoch: id(4),
                content: source,
            },
            super::super::RetentionAudit {
                placement: &placement,
                authority: &mut auditor,
            },
        )
        .expect("governed retention");
        let path_only = rustix::fs::open(
            &root.0,
            rustix::fs::OFlags::PATH | rustix::fs::OFlags::DIRECTORY | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .expect("path-only directory handle");
        handler.store.directory = std::fs::File::from(path_only);
        let observation = handler.remove_location(&request);
        assert_eq!(
            observation,
            Ok(crate::retention::RemovalObservation {
                location_identity: request.location_identity,
                adapter_identity: String::from("summary-zoom-private-vault.v1"),
                outcome: crate::retention::DeletionOutcome::Uncertain,
                record_identity: None,
            })
        );
        assert_eq!((before, entries(&root.0)), (1, 0));
    }
}
