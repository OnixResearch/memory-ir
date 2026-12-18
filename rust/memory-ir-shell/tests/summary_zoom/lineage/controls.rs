mod admission;
mod denials;
mod fixture;
mod generation;
mod helpers;
mod inspection;
mod replay;
#[path = "generation/storage.rs"]
mod storage;
#[path = "controls/zoom.rs"]
mod zoom;

use neural_stream_memory_ir_shell::retention::RemovalPort;

struct SwitchingAudit {
    inner: zoom::custody::FreshAudit,
    changed: std::rc::Rc<std::cell::Cell<bool>>,
    calls: std::rc::Rc<std::cell::Cell<u32>>,
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentAuditAuthority
    for SwitchingAudit
{
    fn observe_audit(
        &mut self,
        source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::custody::AuditObservation<'_>,
        neural_stream_memory_ir_shell::summary_zoom::custody::Error,
    > {
        let next = self
            .calls
            .get()
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?;
        self.calls.set(next);
        if self.changed.get() {
            self.inner
                .grants
                .first_mut()
                .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?
                .review_identity = super::support::id(87);
        }
        neural_stream_memory_ir_shell::summary_zoom::custody::CurrentAuditAuthority::observe_audit(
            &mut self.inner,
            source,
        )
    }
}

#[derive(Default)]
struct LeakProbe {
    calls: u32,
    seen: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::GlobalLocationInventoryPort
    for LeakProbe
{
    fn observe_complete(
        &mut self,
        _request: &neural_stream_memory_ir_core::retention::Request,
        vault: &neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
    ) -> Result<bool, neural_stream_memory_ir_shell::materialization::PortFailure> {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable)?;
        self.seen
            .extend(vault.locations.iter().map(|row| row.location_identity));
        Ok(false)
    }
}

struct DenialCounters<'a> {
    audit: &'a std::cell::Cell<u32>,
    removal: &'a std::cell::Cell<u32>,
    changed: &'a std::cell::Cell<bool>,
}

fn verify_denied_effects(
    handler: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention<
        '_,
        zoom::retention::observed::LocationStore,
        zoom::custody::removal::Authority,
        SwitchingAudit,
    >,
    prepared: &neural_stream_memory_ir_core::retention::Request,
    probe: &mut LeakProbe,
    deletion: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    counters: DenialCounters<'_>,
) -> fixture::TestResult<()> {
    let mut unrelated = prepared.clone();
    unrelated.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("unrelated-b")
            .map_err(|_| "unrelated artifact")?;
    unrelated.content_identity = super::support::id(209);
    let mismatched = handler.execute(
        neural_stream_memory_ir_shell::retention::Request {
            idempotency_identity: super::support::id(195),
            request_identity: super::support::id(196),
            facts: unrelated,
            adapter_identity: "governed-vault-retention".to_string(),
        },
        probe,
    );
    assert!(matches!(
        mismatched,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(counters.audit.get(), 1);
    assert_eq!(counters.removal.get(), 0);
    assert_eq!(probe.calls, 0);
    assert!(probe.seen.is_empty());
    counters.changed.set(true);
    let outcome = handler.execute(
        neural_stream_memory_ir_shell::retention::Request {
            idempotency_identity: super::support::id(197),
            request_identity: super::support::id(198),
            facts: prepared.clone(),
            adapter_identity: "governed-vault-retention".to_string(),
        },
        probe,
    );
    assert!(matches!(
        outcome,
        Err(neural_stream_memory_ir_shell::retention::Failure::ObservationMismatch)
    ));
    assert_eq!(counters.audit.get(), 2);
    assert!(handler.remove_location(deletion).is_err());
    assert_eq!(counters.audit.get(), 3);
    assert_eq!(counters.removal.get(), 0);
    assert_eq!(probe.calls, 0);
    assert!(probe.seen.is_empty());
    Ok(())
}

fn verify_revoked_binding(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    primary: &mut zoom::retention::observed::LocationStore,
    authority: &mut zoom::custody::removal::Authority,
    original: &neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
    scope: neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit<
        '_,
        zoom::custody::FreshAudit,
    >,
) -> fixture::TestResult<()> {
    let auditor = scope.authority;
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
            store,
            primary,
            authority,
            neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
                artifact: original.artifact.clone(),
                epoch: original.epoch,
                content: original.content,
            },
            neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
                placement: scope.placement,
                authority: &mut *auditor,
            },
        )
        .is_err()
    );
    assert_eq!(auditor.calls, 1);
    Ok(())
}

fn reviewed_source_deletion(
    prepared: &neural_stream_memory_ir_core::retention::Request,
    original: &neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
) -> fixture::TestResult<neural_stream_memory_ir_shell::retention::DeletionRequest> {
    let mut sources = prepared.locations.iter().filter(|row| {
        row.content_identity == original.content
            && row.class == neural_stream_memory_ir_core::retention::LocationClass::Replica
    });
    let source = sources.next().ok_or("reviewed source location")?;
    assert!(sources.next().is_none());
    assert!(source.observed);
    Ok(neural_stream_memory_ir_shell::retention::DeletionRequest {
        artifact_id: original.artifact.clone(),
        content_identity: original.content,
        location_identity: source.location_identity,
        location_class: neural_stream_memory_ir_core::retention::LocationClass::Replica,
        action: neural_stream_memory_ir_core::retention::LocationAction::Purge,
        authority_decision: Some(super::support::id(151)),
    })
}

fn verify_denied_audit(
    store: &mut neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore,
    host: &super::ingestion_support::TestHost,
    placement: &neural_stream_memory_ir_shell::summary_zoom::custody::Placement,
    prepared: &neural_stream_memory_ir_core::retention::Request,
    original: neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
) -> fixture::TestResult<()> {
    let mut primary = zoom::retention::observed::LocationStore::new(prepared);
    let before = primary.observed_copies();
    let removal_calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut authority = zoom::custody::removal::Authority {
        now: std::rc::Rc::new(std::cell::Cell::new(120)),
        calls: removal_calls.clone(),
    };
    let mut revoked = zoom::custody::audit(host, original.content, zoom::custody::authority())?;
    revoked.current.can_audit = false;
    verify_revoked_binding(
        store,
        &mut primary,
        &mut authority,
        &original,
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement,
            authority: &mut revoked,
        },
    )?;
    assert_eq!(removal_calls.get(), 0);
    let changed = std::rc::Rc::new(std::cell::Cell::new(false));
    let audit_calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut auditor = SwitchingAudit {
        inner: zoom::custody::audit(host, original.content, zoom::custody::authority())?,
        changed: changed.clone(),
        calls: audit_calls.clone(),
    };
    let deletion = reviewed_source_deletion(prepared, &original)?;
    let mut handler = neural_stream_memory_ir_shell::summary_zoom::custody::GovernedRetention::new(
        store,
        &mut primary,
        &mut authority,
        original,
        neural_stream_memory_ir_shell::summary_zoom::custody::RetentionAudit {
            placement,
            authority: &mut auditor,
        },
    )
    .map_err(|_| "authorized retention binding")?;
    assert_eq!(audit_calls.get(), 1);
    let mut probe = LeakProbe::default();
    verify_denied_effects(
        &mut handler,
        prepared,
        &mut probe,
        &deletion,
        DenialCounters {
            audit: &audit_calls,
            removal: &removal_calls,
            changed: &changed,
        },
    )?;
    drop(handler);
    assert_eq!(primary.observed_copies(), before);
    assert_eq!(primary.effect_calls, 0);
    Ok(())
}

#[test]
fn revoked_or_changed_audit_grant_never_reveals_retained_locations() -> fixture::TestResult<()> {
    let (mut host, node, source, query_policy, artifact) = zoom::published()?;
    let placement = zoom::custody::placement(&host)?;
    let root = zoom::custody::root()?;
    let mut store = zoom::custody::reopen(&root.0)?;
    zoom::custody::historical::capture_with_cache(
        &mut store,
        &mut host,
        &placement,
        zoom::request(node.clone(), source.clone(), query_policy, &artifact, None),
    )?;
    let record = host.source_records[0].clone();
    let inventory = store
        .inventory_for_source(
            record.content_identity,
            &placement,
            &mut zoom::custody::audit(&host, record.content_identity, zoom::custody::authority())?,
        )
        .map_err(|_| "reviewed private inventory")?;
    assert_eq!(inventory.copies.len(), 6);
    assert!(inventory.is_local_enumeration_complete);
    let mut facts = zoom::retention::inventory_facts(&record);
    facts.locations.extend(inventory.locations.iter().cloned());
    facts
        .dependents
        .push(neural_stream_memory_ir_core::retention::Dependent {
            artifact_id: artifact.clone(),
            kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
            state: neural_stream_memory_ir_core::retention::DependentState::Invalidated,
        });
    let prepared = zoom::retention::prepare(&mut host, &node, query_policy, &artifact, facts)?;
    verify_denied_audit(
        &mut store,
        &host,
        &placement,
        &prepared,
        neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource {
            artifact: record.artifact_id,
            epoch: source.epoch.content_identity(),
            content: record.content_identity,
        },
    )
}
