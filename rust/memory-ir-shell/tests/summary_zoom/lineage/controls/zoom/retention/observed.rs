use super::*;

#[path = "observed/withdrawal.rs"]
mod withdrawal;

type PortResult<T> = Result<T, neural_stream_memory_ir_shell::materialization::PortFailure>;

struct Source {
    artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    is_withdrawal_permitted: bool,
    authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
}

#[derive(Clone, Copy)]
pub(super) enum Withdrawal {
    Observe,
    Fail,
}

pub(crate) struct LocationStore {
    pub(super) copies: Vec<neural_stream_memory_ir_core::retention::LocationInventory>,
    pub(super) receipts: Vec<neural_stream_memory_ir_shell::retention::Receipt>,
    pub(crate) effect_calls: u32,
    source: Option<Source>,
    pub(super) withdrawal: Withdrawal,
    /// Whether `prior_receipt` returns a receipt recorded under the identity.
    pub(crate) replays_receipts: bool,
}

impl LocationStore {
    pub(crate) fn new(facts: &neural_stream_memory_ir_core::retention::Request) -> Self {
        Self {
            copies: facts.locations.clone(),
            receipts: Vec::new(),
            effect_calls: 0,
            source: facts.authority.map(|authority| Source {
                artifact_id: facts.artifact_id.clone(),
                content_identity: facts.content_identity,
                policy_identity: facts.policy.policy_identity,
                is_withdrawal_permitted: facts.policy.withdraw_on_expiry,
                authority_decision: authority.decision_identity,
                status: facts.status,
            }),
            withdrawal: Withdrawal::Observe,
            replays_receipts: false,
        }
    }

    pub(crate) fn observed_copies(
        &self,
    ) -> Vec<neural_stream_memory_ir_core::retention::LocationInventory> {
        self.copies.clone()
    }

    pub(super) fn source_status(
        &self,
    ) -> Option<neural_stream_memory_ir_contracts_core::ArtifactStatus> {
        self.source.as_ref().map(|source| source.status)
    }

    pub(super) fn remove_copy(
        &mut self,
        request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    ) -> bool {
        let index = self.copies.iter().position(|copy| {
            copy.location_identity == request.location_identity
                && copy.content_identity == request.content_identity
                && copy.class == request.location_class
        });
        if let Some(index) = index {
            self.copies.remove(index);
            true
        } else {
            false
        }
    }
}

impl neural_stream_memory_ir_shell::retention::WithdrawalPort for LocationStore {
    fn withdraw_eligibility(
        &mut self,
        request: &neural_stream_memory_ir_shell::retention::WithdrawalRequest,
    ) -> PortResult<neural_stream_memory_ir_shell::retention::WithdrawalObservation> {
        self.effect_calls += 1;
        let source = self
            .source
            .as_mut()
            .ok_or(neural_stream_memory_ir_shell::materialization::PortFailure::AuthorityRevoked)?;
        let previous_status = source.status;
        let is_bound = source.artifact_id == request.artifact_id
            && source.content_identity == request.content_identity
            && source.policy_identity == request.policy_identity;
        let is_authorized = source.is_withdrawal_permitted
            && source.authority_decision == request.authority.decision_identity
            && request.current_time >= request.authority.observed_at
            && request.current_time < request.authority.valid_until;
        let is_observed = is_bound
            && is_authorized
            && previous_status == request.previous_status
            && request.next_status
                == neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted
            && matches!(self.withdrawal, Withdrawal::Observe);
        if is_observed {
            source.status = request.next_status;
        }
        Ok(
            neural_stream_memory_ir_shell::retention::WithdrawalObservation {
                artifact_id: source.artifact_id.clone(),
                content_identity: source.content_identity,
                previous_status,
                current_status: source.status,
                policy_identity: source.policy_identity,
                authority_decision: source.authority_decision,
                adapter_identity: "in-memory-source-transition".to_string(),
                record_identity: is_observed.then(|| id(194)),
                is_observed,
            },
        )
    }
}

impl neural_stream_memory_ir_shell::retention::RouteFencePort for LocationStore {
    fn fence_routes(
        &mut self,
        _subject: &neural_stream_memory_ir_shell::retention::Subject,
    ) -> PortResult<neural_stream_memory_ir_shell::retention::FenceObservation> {
        self.effect_calls += 1;
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::Cancelled)
    }
}

impl neural_stream_memory_ir_shell::retention::DisablePort for LocationStore {
    fn disable_subject(
        &mut self,
        _subject: &neural_stream_memory_ir_shell::retention::Subject,
    ) -> PortResult<neural_stream_memory_ir_shell::retention::DisableObservation> {
        self.effect_calls += 1;
        Err(neural_stream_memory_ir_shell::materialization::PortFailure::Cancelled)
    }
}

impl neural_stream_memory_ir_shell::retention::RemovalPort for LocationStore {
    fn remove_location(
        &mut self,
        request: &neural_stream_memory_ir_shell::retention::DeletionRequest,
    ) -> PortResult<neural_stream_memory_ir_shell::retention::RemovalObservation> {
        self.effect_calls += 1;
        let outcome = if self.remove_copy(request) {
            neural_stream_memory_ir_shell::retention::DeletionOutcome::Succeeded
        } else {
            neural_stream_memory_ir_shell::retention::DeletionOutcome::Failed
        };
        Ok(
            neural_stream_memory_ir_shell::retention::RemovalObservation {
                location_identity: request.location_identity,
                adapter_identity: "in-memory-location-store".to_string(),
                outcome,
                record_identity: Some(id(190)),
            },
        )
    }
}

impl neural_stream_memory_ir_shell::retention::ReceiptPort for LocationStore {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> PortResult<Option<neural_stream_memory_ir_shell::retention::Receipt>> {
        let idempotency_blake3 = blake3::Hash::from_bytes(idempotency.digest_bytes()).to_hex();
        Ok(self
            .receipts
            .iter()
            .filter(|_| self.replays_receipts)
            .find(|receipt| receipt.idempotency_blake3 == idempotency_blake3.as_str())
            .cloned())
    }

    fn record_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::retention::Receipt,
    ) -> PortResult<()> {
        self.effect_calls += 1;
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

pub(super) fn request(
    facts: neural_stream_memory_ir_core::retention::Request,
) -> neural_stream_memory_ir_shell::retention::Request {
    neural_stream_memory_ir_shell::retention::Request {
        idempotency_identity: id(191),
        request_identity: id(192),
        facts,
        adapter_identity: "in-memory-retention-observation".to_string(),
    }
}

fn assert_sibling_retained(
    host: &mut super::super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
) -> Fixture {
    let sibling = host.source_records[1].clone();
    let sibling_facts = host
        .observe(
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact: &sibling.artifact_id,
                content: sibling.content_identity,
                is_node: false,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
            source.principal_identity,
        )
        .map_err(|_| "sibling current observation")?;
    assert_eq!(sibling_facts.content, sibling.content_identity);
    assert_eq!(
        sibling_facts.retention,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained
    );
    Ok(())
}

// r[verify summary_zoom.retention.purged_source_is_requested_historically]
#[test]
fn purge_closes_historical_cursor_before_any_source_read() -> Fixture {
    let (mut host, node, source, query_policy, artifact) = super::super::published()?;
    let cursor = super::super::first_cursor(&mut host, &node, &source, query_policy, &artifact)?;
    let record = host.source_records[0].clone();
    let mut input = inventory_facts(&record);
    input.dependents = vec![dependent(
        &artifact,
        neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
    )];
    let mut facts = prepare(&mut host, &node, query_policy, &artifact, input)?;
    assert_eq!(facts.required_copies.len(), 3);
    // This fixture observes deletion of the original source primary. Its
    // retained candidate/manifest are unremoved derivatives, so a global
    // complete-deletion claim must remain false even though source purge is
    // independently observed.
    facts.inventory_complete = false;
    let mut store = LocationStore::new(&facts);
    let outcome = neural_stream_memory_ir_shell::retention::execute(&mut store, request(facts))
        .map_err(|_| "observed retention operation")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("new retention receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::DeletionIncomplete
    );
    assert!(!receipt.payload_deleted);
    assert!(!receipt.deletion_complete);
    assert!(
        receipt
            .effects
            .iter()
            .any(|effect| effect.class == "location" && effect.is_observed)
    );
    assert!(store.copies.is_empty());
    assert_eq!(store.receipts.len(), 1);
    host.source_bytes[0].clear();
    observe_current(
        &mut host,
        &source,
        &record.artifact_id,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Purged,
    )?;
    let before = host.source_reads;
    let page = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::super::request(node, source.clone(), query_policy, &artifact, Some(cursor)),
    )
    .map_err(|_| "historical purge audit")?;
    assert_eq!(
        page,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before);
    assert!(host.source_bytes[0].is_empty());
    assert_sibling_retained(&mut host, &source)
}
