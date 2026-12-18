#[path = "removal/request.rs"]
mod request;

use neural_stream_memory_ir_shell::retention::RemovalPort;

pub(crate) struct Authority {
    pub(crate) now: std::rc::Rc<std::cell::Cell<i64>>,
    pub(crate) calls: std::rc::Rc<std::cell::Cell<u32>>,
}

pub(super) struct Completeness {
    pub(super) external_primary: Vec<neural_stream_memory_ir_core::retention::LocationInventory>,
    pub(super) calls: u32,
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::GlobalLocationInventoryPort
    for Completeness
{
    fn observe_complete(
        &mut self,
        request: &neural_stream_memory_ir_core::retention::Request,
        vault: &neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
    ) -> Result<bool, neural_stream_memory_ir_shell::materialization::PortFailure> {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?;
        Ok(self.external_primary.iter().any(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
                && location.content_identity == request.content_identity
                && location.observed
        }) && vault
            .locations
            .iter()
            .all(|location| request.locations.contains(location)))
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalAuthority for Authority {
    fn observe_removal(
        &mut self,
        request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalGrant,
        neural_stream_memory_ir_shell::materialization::PortFailure,
    > {
        let next_calls = self
            .calls
            .get()
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?;
        self.calls.set(next_calls);
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalGrant {
                request: request.clone(),
                decision_identity: super::super::super::super::support::id(151),
                observed_at: 110,
                valid_until: 200,
                current_time: self.now.get(),
                can_evict: true,
                can_purge: true,
            },
        )
    }
}

fn unknown_stage_facts(
    store: &neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &mut super::super::super::super::ingestion_support::TestHost,
    root: &std::path::Path,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    request: neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'_>,
) -> super::TestResult<(
    neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
    neural_stream_memory_ir_core::retention::Request,
)> {
    std::fs::write(root.join(".unattributed.stage"), b"not yet inventoried")
        .map_err(|_| "unknown stage")?;
    let source_record = host.source_records[0].clone();
    let inventory = store
        .inventory_for_source(
            source_record.content_identity,
            placement,
            &mut super::audit(host, source_record.content_identity, super::authority())?,
        )
        .map_err(|_| "restricted inventory")?;
    assert_eq!(inventory.copies.len(), 6);
    assert!(!inventory.is_local_enumeration_complete);
    assert!(inventory.locations.iter().any(|row| !row.observed));
    let mut facts = super::super::retention::inventory_facts(&source_record);
    facts.locations.extend(inventory.locations.iter().cloned());
    facts.inventory_complete = true; // caller's incorrect assertion must not survive vault scan
    facts
        .dependents
        .push(neural_stream_memory_ir_core::retention::Dependent {
            artifact_id: request.artifact.clone(),
            kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
            state: neural_stream_memory_ir_core::retention::DependentState::Invalidated,
        });
    let mut prepared = super::super::retention::prepare(
        host,
        &request.node_request,
        request.node_policy,
        request.artifact,
        facts,
    )?;
    super::name_vault_copies(&mut prepared, &inventory);
    Ok((inventory, prepared))
}

fn reject_invalid_removals(
    handler: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention<
        '_,
        super::super::retention::observed::LocationStore,
        Authority,
        super::FreshAudit,
    >,
    request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    calls: &std::cell::Cell<u32>,
) -> super::TestResult<()> {
    assert!(handler.remove_location(request).is_err());
    assert!(
        handler
            .remove_location(&neural_stream_memory_ir_shell::retention::DeletionRequest {
                location_class: neural_stream_memory_ir_core::retention::LocationClass::Cache,
                ..request.clone()
            })
            .is_err()
    );
    assert!(calls.get() >= 1);
    Ok(())
}

fn verify_incomplete_receipt(
    outcome: neural_stream_memory_ir_shell::retention::Outcome,
    root: &std::path::Path,
) -> super::TestResult<()> {
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("new retention receipt");
    };
    assert!(!receipt.deletion_complete);
    assert!(!receipt.payload_deleted);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::DeletionIncomplete
    );
    assert!(
        receipt
            .effects
            .iter()
            .any(|effect| effect.class == "location" && effect.is_observed)
    );
    assert_eq!(
        std::fs::read(root.join(".unattributed.stage")).map_err(|_| "retained unknown stage")?,
        b"not yet inventoried"
    );
    Ok(())
}

struct IncompletePurge<'a> {
    root: &'a std::path::Path,
    audit:
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit<'a, super::FreshAudit>,
}

fn observe_incomplete_purge(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    prepared: neural_stream_memory_ir_core::retention::Request,
    original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
    vault_location: neural_stream_memory_ir_contracts_core::ContentIdentity,
    scope: IncompletePurge<'_>,
) -> super::TestResult<()> {
    let initial_entries = std::fs::read_dir(scope.root)
        .map_err(|_| "initial inventory")?
        .count();
    let clock = std::rc::Rc::new(std::cell::Cell::new(200));
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut authority = Authority {
        now: clock.clone(),
        calls: calls.clone(),
    };
    let mut primary = super::super::retention::observed::LocationStore::new(&prepared);
    let external_primary = primary
        .observed_copies()
        .into_iter()
        .filter(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
        })
        .collect();
    let mut completeness = Completeness {
        external_primary,
        calls: 0,
    };
    let request = request::purge(&original, vault_location);
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        store,
        &mut primary,
        &mut authority,
        original,
        scope.audit,
    )
    .map_err(|_| "retention vault binding")?;
    reject_invalid_removals(&mut handler, &request, &calls)?;
    assert_eq!(
        std::fs::read_dir(scope.root)
            .map_err(|_| "denied removal inventory")?
            .count(),
        initial_entries
    );
    clock.set(120);
    // The unknown stage leaves the vault enumeration incomplete, so the
    // caller's complete-inventory claim is refused with nothing removed,
    // never weakened while its request identity still names the claim.
    assert!(prepared.inventory_complete);
    let refused = handler.execute(
        neural_stream_memory_ir_shell::retention::Request {
            idempotency_identity: super::super::super::super::support::id(189),
            request_identity: super::super::super::super::support::id(190),
            facts: prepared.clone(),
            adapter_identity: "governed-vault-retention".to_string(),
        },
        &mut completeness,
    );
    assert!(matches!(
        refused,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(
        std::fs::read_dir(scope.root)
            .map_err(|_| "refused retention inventory")?
            .count(),
        initial_entries
    );
    let mut honest = prepared;
    honest.inventory_complete = false;
    let outcome = handler
        .execute(
            neural_stream_memory_ir_shell::retention::Request {
                idempotency_identity: super::super::super::super::support::id(191),
                request_identity: super::super::super::super::support::id(192),
                facts: honest,
                adapter_identity: "governed-vault-retention".to_string(),
            },
            &mut completeness,
        )
        .map_err(|_| "accepted retention execution")?;
    assert!(
        std::fs::read_dir(scope.root)
            .map_err(|_| "accepted removal inventory")?
            .count()
            < initial_entries
    );
    verify_incomplete_receipt(outcome, scope.root)
}

// Storage control: retention requires current purge and remains incomplete with unknown stages.
#[test]
fn accepted_retention_requires_current_purge_and_stays_incomplete_with_unknown_stage()
-> super::TestResult<()> {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let root = super::root()?;
    let source_record = host.source_records[0].clone();
    let mut store = super::reopen(&root.0)?;
    super::historical::capture_with_cache(
        &mut store,
        &mut host,
        &placement,
        super::super::request(node.clone(), source.clone(), query_policy, &artifact, None),
    )?;
    let (inventory, prepared) = unknown_stage_facts(
        &store,
        &mut host,
        &root.0,
        &placement,
        super::super::request(node, source.clone(), query_policy, &artifact, None),
    )?;
    let vault_source = inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("vault source")?;
    assert_eq!(vault_source.content, source_record.content_identity);
    assert_eq!(inventory.unknown_locations.len(), 1);
    let mut auditor = super::audit(&host, source_record.content_identity, super::authority())?;
    observe_incomplete_purge(
        &mut store,
        prepared,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: source_record.artifact_id.clone(),
            epoch: source.epoch.content_identity(),
            content: source_record.content_identity,
        },
        vault_source.location,
        IncompletePurge {
            root: &root.0,
            audit: neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
                placement: &placement,
                authority: &mut auditor,
            },
        },
    )?;
    assert!(
        store
            .read_exact(
                neural_stream_memory_ir_shell::summary_zoom::custody::ReadTarget {
                    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source,
                    artifact: &source_record.artifact_id,
                    epoch: source.epoch.content_identity(),
                    content: source_record.content_identity,
                },
                &placement,
                &mut super::reader(super::authority())
            )
            .is_err()
    );
    Ok(())
}

type TestHost = super::super::super::super::ingestion_support::TestHost;

struct RemovalFixture {
    host: TestHost,
    original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
    placement: neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    root: super::Root,
    store: neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    inventory: neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
    prepared: neural_stream_memory_ir_core::retention::Request,
}

fn removal_fixture(
    partial: bool,
    include_vault_locations: bool,
) -> super::TestResult<RemovalFixture> {
    let (mut host, node, source, policy, artifact) = super::super::published()?;
    let placement = super::placement(&host)?;
    let root = super::root()?;
    let mut store = super::reopen(&root.0)?;
    if partial {
        let mut writer = super::FreshWrite::new();
        writer.revoke_on = Some(2);
        let result =
            neural_stream_memory_ir_shell::summary_zoom::custody::persist_from_authorized_read(
                &mut store,
                &mut host,
                neural_stream_memory_ir_shell::summary_zoom::custody::CaptureRequest {
                    node: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                        request: node.clone(),
                        policy,
                    },
                    source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                        request: source.clone(),
                        policy,
                    },
                    artifact: &artifact,
                    current: super::authority(),
                },
                &placement,
                &mut writer,
            );
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)
        ));
    } else {
        super::historical::capture_with_cache(
            &mut store,
            &mut host,
            &placement,
            super::super::request(node.clone(), source.clone(), policy, &artifact, None),
        )?;
    }
    let source_record = host.source_records[0].clone();
    let inventory = store
        .inventory_for_source(
            source_record.content_identity,
            &placement,
            &mut super::audit(&host, source_record.content_identity, super::authority())?,
        )
        .map_err(|_| "initial private inventory")?;
    assert_eq!(inventory.copies.len(), if partial { 1 } else { 6 });
    let mut facts = super::super::retention::inventory_facts(&source_record);
    facts
        .dependents
        .push(neural_stream_memory_ir_core::retention::Dependent {
            artifact_id: artifact.clone(),
            kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
            state: neural_stream_memory_ir_core::retention::DependentState::Invalidated,
        });
    let mut prepared =
        super::super::retention::prepare(&mut host, &node, policy, &artifact, facts)?;
    for (index, content_identity) in prepared.required_copies.iter().copied().enumerate() {
        if !prepared.locations.iter().any(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
                && location.content_identity == content_identity
        }) {
            let offset = u8::try_from(index).map_err(|_| "primary location offset")?;
            prepared
                .locations
                .push(neural_stream_memory_ir_core::retention::LocationInventory {
                    class: neural_stream_memory_ir_core::retention::LocationClass::Primary,
                    location_identity: super::super::super::super::support::id(
                        160u8
                            .checked_add(offset)
                            .ok_or("primary location identity")?,
                    ),
                    content_identity,
                    observed: true,
                });
        }
    }
    if include_vault_locations {
        prepared
            .locations
            .extend(inventory.locations.iter().cloned());
    }
    super::name_vault_copies(&mut prepared, &inventory);
    Ok(RemovalFixture {
        host,
        original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: source_record.artifact_id,
            epoch: source.epoch.content_identity(),
            content: source_record.content_identity,
        },
        placement,
        root,
        store,
        inventory,
        prepared,
    })
}

struct ForcedCompleteness {
    result: bool,
    calls: u32,
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::GlobalLocationInventoryPort
    for ForcedCompleteness
{
    fn observe_complete(
        &mut self,
        _request: &neural_stream_memory_ir_core::retention::Request,
        _vault: &neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
    ) -> Result<bool, neural_stream_memory_ir_shell::materialization::PortFailure> {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?;
        Ok(self.result)
    }
}

fn execute_facts(
    fixture: &mut RemovalFixture,
    facts: neural_stream_memory_ir_core::retention::Request,
    completeness: &mut impl neural_stream_memory_ir_shell::summary_zoom::custody::GlobalLocationInventoryPort,
) -> super::TestResult<
    Result<
        neural_stream_memory_ir_shell::retention::Outcome,
        neural_stream_memory_ir_shell::retention::Failure,
    >,
> {
    let mut primary = super::super::retention::observed::LocationStore::new(&facts);
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut authority = Authority {
        now: std::rc::Rc::new(std::cell::Cell::new(120)),
        calls,
    };
    let mut auditor = super::audit(&fixture.host, fixture.original.content, super::authority())?;
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        &mut fixture.store,
        &mut primary,
        &mut authority,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: fixture.original.artifact.clone(),
            epoch: fixture.original.epoch,
            content: fixture.original.content,
        },
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement: &fixture.placement,
            authority: &mut auditor,
        },
    )
    .map_err(|_| "governed retention binding")?;
    Ok(handler.execute(
        neural_stream_memory_ir_shell::retention::Request {
            idempotency_identity: super::super::super::super::support::id(191),
            request_identity: super::super::super::super::support::id(192),
            facts,
            adapter_identity: "governed-vault-retention".to_string(),
        },
        completeness,
    ))
}

fn execute_fixture(
    fixture: &mut RemovalFixture,
    completeness: &mut impl neural_stream_memory_ir_shell::summary_zoom::custody::GlobalLocationInventoryPort,
) -> super::TestResult<
    Result<
        neural_stream_memory_ir_shell::retention::Outcome,
        neural_stream_memory_ir_shell::retention::Failure,
    >,
> {
    execute_facts(fixture, fixture.prepared.clone(), completeness)
}

fn deletion_for(
    fixture: &RemovalFixture,
    kind: neural_stream_memory_ir_shell::summary_zoom::custody::Kind,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    location: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_shell::retention::DeletionRequest {
    let is_cache = kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache;
    neural_stream_memory_ir_shell::retention::DeletionRequest {
        artifact_id: fixture.original.artifact.clone(),
        content_identity: content,
        location_identity: location,
        location_class: if is_cache {
            neural_stream_memory_ir_core::retention::LocationClass::Cache
        } else {
            neural_stream_memory_ir_core::retention::LocationClass::Replica
        },
        action: if is_cache {
            neural_stream_memory_ir_core::retention::LocationAction::Evict
        } else {
            neural_stream_memory_ir_core::retention::LocationAction::Purge
        },
        authority_decision: (!is_cache).then_some(super::super::super::super::support::id(151)),
    }
}

fn remove_once<A: neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalAuthority>(
    fixture: &mut RemovalFixture,
    request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    authority: &mut A,
) -> super::TestResult<
    Result<
        neural_stream_memory_ir_shell::retention::RemovalObservation,
        neural_stream_memory_ir_shell::materialization::PortFailure,
    >,
> {
    let mut primary = super::super::retention::observed::LocationStore::new(&fixture.prepared);
    let mut auditor = super::audit(&fixture.host, fixture.original.content, super::authority())?;
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        &mut fixture.store,
        &mut primary,
        authority,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: fixture.original.artifact.clone(),
            epoch: fixture.original.epoch,
            content: fixture.original.content,
        },
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement: &fixture.placement,
            authority: &mut auditor,
        },
    )
    .map_err(|_| "governed retention binding")?;
    Ok(handler.remove_location(request))
}

fn file_for_location(
    root: &std::path::Path,
    location: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<std::path::PathBuf, neural_stream_memory_ir_shell::materialization::PortFailure> {
    for entry in std::fs::read_dir(root)
        .map_err(|_| neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?
    {
        let entry = entry.map_err(|_| {
            neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable
        })?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable);
        };
        let identity = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(name.as_bytes()).as_bytes(),
        );
        if identity == location {
            return Ok(entry.path());
        }
    }
    Err(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)
}

struct ConfiguredAuthority {
    observed_at: i64,
    valid_until: i64,
    current_time: i64,
    decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    can_evict: bool,
    can_purge: bool,
    calls: u32,
    unlink_before_grant: Option<std::path::PathBuf>,
}

impl ConfiguredAuthority {
    fn valid() -> Self {
        Self {
            observed_at: 110,
            valid_until: 200,
            current_time: 120,
            decision_identity: super::super::super::super::support::id(151),
            can_evict: true,
            can_purge: true,
            calls: 0,
            unlink_before_grant: None,
        }
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalAuthority
    for ConfiguredAuthority
{
    fn observe_removal(
        &mut self,
        request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalGrant,
        neural_stream_memory_ir_shell::materialization::PortFailure,
    > {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?;
        if let Some(root) = &self.unlink_before_grant {
            std::fs::remove_file(file_for_location(root, request.location_identity)?).map_err(
                |_| neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable,
            )?;
        }
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::custody::CurrentRemovalGrant {
                request: request.clone(),
                decision_identity: self.decision_identity,
                observed_at: self.observed_at,
                valid_until: self.valid_until,
                current_time: self.current_time,
                can_evict: self.can_evict,
                can_purge: self.can_purge,
            },
        )
    }
}

// A source-only private inventory is accepted when the original source exists.
#[test]
fn governed_retention_accepts_a_source_only_inventory() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    for copy in fixture.inventory.copies.iter().filter(|copy| {
        copy.kind != neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
    }) {
        std::fs::remove_file(
            file_for_location(&fixture.root.0, copy.location).map_err(|_| "copy path")?,
        )
        .map_err(|_| "remove derivative copy")?;
    }
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut authority = ConfiguredAuthority::valid();
    let removed = remove_once(&mut fixture, &request, &mut authority)?
        .map_err(|_| "source-only authorized removal")?;
    assert_eq!(
        removed.outcome,
        neural_stream_memory_ir_shell::retention::DeletionOutcome::Succeeded
    );
    Ok(())
}

// A residual derivative keeps the governed retention binding after source removal.
#[test]
fn governed_retention_accepts_a_residual_only_inventory() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let mut authority = ConfiguredAuthority::valid();
    let source_request = deletion_for(&fixture, source.kind, source.content, source.location);
    let removed_source =
        remove_once(&mut fixture, &source_request, &mut authority)?.map_err(|_| "source purge")?;
    assert_eq!(
        removed_source.outcome,
        neural_stream_memory_ir_shell::retention::DeletionOutcome::Succeeded
    );
    let residual = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind != neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("residual copy")?
        .clone();
    let residual_request =
        deletion_for(&fixture, residual.kind, residual.content, residual.location);
    let removed_residual = remove_once(&mut fixture, &residual_request, &mut authority)?
        .map_err(|_| "residual purge")?;
    assert_eq!(
        removed_residual.outcome,
        neural_stream_memory_ir_shell::retention::DeletionOutcome::Succeeded
    );
    Ok(())
}

// A binding to the absent (all-zero) source epoch is refused before the
// vault is scanned; the source's real epoch binds after one scan.
#[test]
fn governed_retention_refuses_a_zero_source_epoch() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let mut primary = super::super::retention::observed::LocationStore::new(&fixture.prepared);
    let mut authority = ConfiguredAuthority::valid();
    let zero = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    for (epoch, expected) in [(zero, (false, 0)), (fixture.original.epoch, (true, 1))] {
        let mut auditor =
            super::audit(&fixture.host, fixture.original.content, super::authority())?;
        let is_bound =
            neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
                &mut fixture.store,
                &mut primary,
                &mut authority,
                neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
                    artifact: fixture.original.artifact.clone(),
                    epoch,
                    content: fixture.original.content,
                },
                neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
                    placement: &fixture.placement,
                    authority: &mut auditor,
                },
            )
            .is_ok();
        assert_eq!((is_bound, auditor.calls), expected);
    }
    Ok(())
}

// A source artifact mismatch is refused before global inventory is observed.
#[test]
fn governed_retention_rejects_a_mismatched_source_artifact() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let mut facts = fixture.prepared.clone();
    facts.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse("unrelated-a")
        .map_err(|_| "unrelated artifact")?;
    let mut completeness = ForcedCompleteness {
        result: true,
        calls: 0,
    };
    let result = execute_facts(&mut fixture, facts, &mut completeness)?;
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(completeness.calls, 0);
    Ok(())
}

// A source content mismatch is refused before global inventory is observed.
#[test]
fn governed_retention_rejects_a_mismatched_source_content() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let mut facts = fixture.prepared.clone();
    facts.content_identity = super::super::super::super::support::id(209);
    let mut completeness = ForcedCompleteness {
        result: true,
        calls: 0,
    };
    let result = execute_facts(&mut fixture, facts, &mut completeness)?;
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(completeness.calls, 0);
    Ok(())
}

/// The number of entries in the private vault directory.
fn vault_entries(root: &std::path::Path) -> super::TestResult<usize> {
    Ok(std::fs::read_dir(root)
        .map_err(|_| "private vault listing")?
        .count())
}

// An incomplete local vault enumeration refuses a complete-inventory claim
// with nothing removed: running would weaken facts that the request identity
// names. Without the claim the same purge runs and stays incomplete.
#[test]
fn incomplete_local_enumeration_refuses_a_complete_inventory_claim() -> super::TestResult<()> {
    let mut fixture = removal_fixture(true, true)?;
    let external_primary = fixture
        .prepared
        .locations
        .iter()
        .filter(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
        })
        .cloned()
        .collect();
    let mut completeness = Completeness {
        external_primary,
        calls: 0,
    };
    let entries = vault_entries(&fixture.root.0)?;
    assert!(fixture.prepared.inventory_complete);
    assert!(matches!(
        execute_fixture(&mut fixture, &mut completeness)?,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(vault_entries(&fixture.root.0)?, entries);
    let mut facts = fixture.prepared.clone();
    facts.inventory_complete = false;
    let outcome = execute_facts(&mut fixture, facts, &mut completeness)?
        .map_err(|_| "incomplete inventory receipt")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("observed incomplete receipt");
    };
    assert!(!receipt.deletion_complete);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::DeletionIncomplete
    );
    Ok(())
}

// A vault location that the request leaves out is refused, never appended
// under an identity that does not name it; named, the same location is
// removed and observed.
#[test]
fn omitted_private_location_is_refused_rather_than_appended() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, false)?;
    // No completeness claim, so the left-out location is the only reason.
    fixture.prepared.inventory_complete = false;
    let source_location = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .location;
    let mut completeness = ForcedCompleteness {
        result: true,
        calls: 0,
    };
    let entries = vault_entries(&fixture.root.0)?;
    assert!(matches!(
        execute_fixture(&mut fixture, &mut completeness)?,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(vault_entries(&fixture.root.0)?, entries);
    let mut facts = fixture.prepared.clone();
    facts
        .locations
        .extend(fixture.inventory.locations.iter().cloned());
    let outcome = execute_facts(&mut fixture, facts, &mut completeness)?
        .map_err(|_| "named location receipt")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("observed location receipt");
    };
    let expected_suffix = blake3::Hash::from_bytes(source_location.digest_bytes())
        .to_hex()
        .to_string();
    assert!(receipt.effects.iter().any(|effect| {
        effect.class == "location"
            && effect.subject.ends_with(&expected_suffix)
            && effect.is_observed
    }));
    Ok(())
}

// An independently incomplete global location observation refuses a
// complete-inventory claim; without the claim the purge runs and stays
// incomplete.
#[test]
fn incomplete_external_inventory_refuses_a_complete_inventory_claim() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let mut completeness = ForcedCompleteness {
        result: false,
        calls: 0,
    };
    let entries = vault_entries(&fixture.root.0)?;
    assert!(matches!(
        execute_fixture(&mut fixture, &mut completeness)?,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(vault_entries(&fixture.root.0)?, entries);
    let mut facts = fixture.prepared.clone();
    facts.inventory_complete = false;
    let outcome = execute_facts(&mut fixture, facts, &mut completeness)?
        .map_err(|_| "external-incomplete receipt")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("observed external-incomplete receipt");
    };
    assert!(!receipt.deletion_complete);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::DeletionIncomplete
    );
    assert_eq!(completeness.calls, 2);
    Ok(())
}

// A vault copy that the request does not name as required is refused, never
// appended under an identity that does not name it; with every copy named
// the purge runs and completes.
#[test]
fn unnamed_vault_copy_is_refused_rather_than_appended() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let receipt_copy = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind
                == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::AdmissionReceipt
        })
        .ok_or("admission receipt copy")?
        .content;
    let mut facts = fixture.prepared.clone();
    assert!(facts.required_copies.contains(&receipt_copy));
    facts
        .required_copies
        .retain(|content| *content != receipt_copy);
    let mut completeness = ForcedCompleteness {
        result: true,
        calls: 0,
    };
    let entries = vault_entries(&fixture.root.0)?;
    assert!(matches!(
        execute_facts(&mut fixture, facts, &mut completeness)?,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(vault_entries(&fixture.root.0)?, entries);
    let outcome =
        execute_fixture(&mut fixture, &mut completeness)?.map_err(|_| "named copy receipt")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("observed purge receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::PayloadPurged
    );
    assert!(receipt.deletion_complete);
    Ok(())
}

// An exact retry of a recorded request replays its receipt before the vault
// is scanned again, although the first run changed the vault: the evicted
// cache now leaves the scan incomplete, which would refuse the claim.
#[test]
fn exact_retry_replays_before_rescanning_the_vault() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    fixture.prepared.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
    let mut primary = super::super::retention::observed::LocationStore::new(&fixture.prepared);
    primary.replays_receipts = true;
    let mut completeness = ForcedCompleteness {
        result: true,
        calls: 0,
    };
    let mut authority = Authority {
        now: std::rc::Rc::new(std::cell::Cell::new(120)),
        calls: std::rc::Rc::new(std::cell::Cell::new(0)),
    };
    let mut outcomes = Vec::new();
    let mut audit_calls = Vec::new();
    let mut completeness_calls = Vec::new();
    for _attempt in 0..2 {
        let mut auditor =
            super::audit(&fixture.host, fixture.original.content, super::authority())?;
        let mut handler =
            neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
                &mut fixture.store,
                &mut primary,
                &mut authority,
                neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
                    artifact: fixture.original.artifact.clone(),
                    epoch: fixture.original.epoch,
                    content: fixture.original.content,
                },
                neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
                    placement: &fixture.placement,
                    authority: &mut auditor,
                },
            )
            .map_err(|_| "governed retention binding")?;
        let outcome = handler
            .execute(
                neural_stream_memory_ir_shell::retention::Request {
                    idempotency_identity: super::super::super::super::support::id(191),
                    request_identity: super::super::super::super::support::id(192),
                    facts: fixture.prepared.clone(),
                    adapter_identity: "governed-vault-retention".to_string(),
                },
                &mut completeness,
            )
            .map_err(|_| "cache eviction or its replay")?;
        drop(handler);
        outcomes.push(outcome);
        audit_calls.push(auditor.calls);
        completeness_calls.push(completeness.calls);
    }
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = &outcomes[0] else {
        return Err("observed cache eviction");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::CacheEvicted
    );
    assert_eq!(
        outcomes[1],
        neural_stream_memory_ir_shell::retention::Outcome::Replay(receipt.clone())
    );
    // The retry adds only the binding's own scan and no completeness call.
    assert_eq!(audit_calls[1], 1);
    assert_eq!(completeness_calls[1], completeness_calls[0]);
    Ok(())
}

// The removal request is bound to the exact governed source artifact.
#[test]
fn wrong_removal_artifact_returns_authority_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let mut request = deletion_for(&fixture, source.kind, source.content, source.location);
    request.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse("wrong-root")
        .map_err(|_| "wrong root")?;
    let mut authority = ConfiguredAuthority::valid();
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    Ok(())
}

// A previously inventoried vault name that vanishes remains an unavailable target.
#[test]
fn vanished_vault_copy_returns_unavailable_not_authority_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let cache = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache)
        .ok_or("cache copy")?
        .clone();
    let request = deletion_for(&fixture, cache.kind, cache.content, cache.location);
    let mut primary = super::super::retention::observed::LocationStore::new(&fixture.prepared);
    let mut auditor = super::audit(&fixture.host, fixture.original.content, super::authority())?;
    let mut authority = ConfiguredAuthority::valid();
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        &mut fixture.store,
        &mut primary,
        &mut authority,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: fixture.original.artifact.clone(),
            epoch: fixture.original.epoch,
            content: fixture.original.content,
        },
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement: &fixture.placement,
            authority: &mut auditor,
        },
    )
    .map_err(|_| "governed retention binding")?;
    let cache_path =
        file_for_location(&fixture.root.0, cache.location).map_err(|_| "cache fixture path")?;
    std::fs::remove_file(cache_path).map_err(|_| "remove fixture copy")?;
    assert!(matches!(
        handler.remove_location(&request),
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)
    ));
    assert_eq!(authority.calls, 0);
    Ok(())
}

// A failed current inventory audit maps to the coarse unavailable port failure.
#[test]
fn failed_removal_inventory_audit_returns_unavailable() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut primary = super::super::retention::observed::LocationStore::new(&fixture.prepared);
    let mut authority = ConfiguredAuthority::valid();
    let inner = super::audit(&fixture.host, fixture.original.content, super::authority())?;
    let mut auditor = FailSecondAudit { inner, calls: 0 };
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        &mut fixture.store,
        &mut primary,
        &mut authority,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: fixture.original.artifact.clone(),
            epoch: fixture.original.epoch,
            content: fixture.original.content,
        },
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement: &fixture.placement,
            authority: &mut auditor,
        },
    )
    .map_err(|_| "initial governed retention binding")?;
    assert!(matches!(
        handler.remove_location(&request),
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)
    ));
    assert_eq!(auditor.calls, 2);
    Ok(())
}

struct FailSecondAudit {
    inner: super::FreshAudit,
    calls: u32,
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentAuditAuthority
    for FailSecondAudit
{
    fn observe_audit(
        &mut self,
        source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::custody::AuditObservation<'_>,
        neural_stream_memory_ir_shell::summary_zoom::custody::Error,
    > {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?;
        if self.calls == 2 {
            return Err(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable);
        }
        neural_stream_memory_ir_shell::summary_zoom::custody::CurrentAuditAuthority::observe_audit(
            &mut self.inner,
            source,
        )
    }
}

// A removal request must agree with the copy's observed location class.
#[test]
fn wrong_location_class_returns_authority_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let mut request = deletion_for(&fixture, source.kind, source.content, source.location);
    request.location_class = neural_stream_memory_ir_core::retention::LocationClass::Cache;
    let mut authority = ConfiguredAuthority::valid();
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    assert_eq!(authority.calls, 0);
    Ok(())
}

// A source copy cannot be removed through the cache-only eviction action.
#[test]
fn source_copy_rejects_cache_eviction_with_authority_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let mut request = deletion_for(&fixture, source.kind, source.content, source.location);
    request.action = neural_stream_memory_ir_core::retention::LocationAction::Evict;
    let mut authority = ConfiguredAuthority::valid();
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    assert_eq!(authority.calls, 0);
    Ok(())
}

// A future-dated policy observation is not current for removal.
#[test]
fn future_removal_grant_is_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut authority = ConfiguredAuthority::valid();
    authority.observed_at = 130;
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    assert_eq!(authority.calls, 1);
    Ok(())
}

// A cache eviction grant with an absent decision identity is not usable.
#[test]
fn zero_identity_eviction_grant_is_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let cache = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Cache)
        .ok_or("cache copy")?
        .clone();
    let request = deletion_for(&fixture, cache.kind, cache.content, cache.location);
    let mut authority = ConfiguredAuthority::valid();
    authority.decision_identity =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    assert_eq!(authority.calls, 1);
    Ok(())
}

// The observation instant itself is included in the current grant interval.
#[test]
fn equal_observation_and_effect_times_allow_removal() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut authority = ConfiguredAuthority::valid();
    authority.current_time = authority.observed_at;
    let removed = remove_once(&mut fixture, &request, &mut authority)?
        .map_err(|_| "inclusive current grant")?;
    assert_eq!(
        removed.outcome,
        neural_stream_memory_ir_shell::retention::DeletionOutcome::Succeeded
    );
    Ok(())
}

// Purge permission is independently required even for an exact current grant.
#[test]
fn purge_without_current_permission_is_revoked() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut authority = ConfiguredAuthority::valid();
    authority.can_purge = false;
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)
    ));
    assert_eq!(authority.calls, 1);
    Ok(())
}

// An unlink failure remains an unavailable removal even if the leaf is already absent.
#[test]
fn unlink_failure_is_not_hidden_by_absence_readback() -> super::TestResult<()> {
    let mut fixture = removal_fixture(false, true)?;
    let source = fixture
        .inventory
        .copies
        .iter()
        .find(|copy| {
            copy.kind == neural_stream_memory_ir_shell::summary_zoom::custody::Kind::Source
        })
        .ok_or("source copy")?
        .clone();
    let request = deletion_for(&fixture, source.kind, source.content, source.location);
    let mut authority = ConfiguredAuthority::valid();
    authority.unlink_before_grant = Some(fixture.root.0.clone());
    assert!(matches!(
        remove_once(&mut fixture, &request, &mut authority)?,
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)
    ));
    assert_eq!(authority.calls, 1);
    Ok(())
}
