//! Authorized atomic commit and snapshot-bound query.

/// Build one repository transaction request derived from `label`.
pub(super) fn transaction(
    label: &str,
    expected_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    mode: neural_stream_memory_ir_store_core::store::TransactionMode,
) -> neural_stream_memory_ir_store_core::store::TransactionRequest {
    debug_assert!(!label.is_empty());
    let derive = |part: &str| {
        super::super::Domain("neural-stream.pilot-transaction.v1").named(&format!("{label}:{part}"))
    };
    let kind = match mode {
        neural_stream_memory_ir_store_core::store::TransactionMode::Commit => {
            neural_stream_memory_ir_store_core::store::EventKind::CommitPlanned
        }
        neural_stream_memory_ir_store_core::store::TransactionMode::Rollback { .. } => {
            neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned
        }
    };
    let request = neural_stream_memory_ir_store_core::store::TransactionRequest {
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(derive(
                "transaction",
            )),
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(derive(
                "idempotency",
            )),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            derive("request"),
        ),
        expected_parent,
        new_epoch_identity: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            derive("epoch"),
        ),
        next_artifact_set_identity: derive("artifacts"),
        next_graph_identity: derive("graph"),
        next_status_set_identity: derive("statuses"),
        artifact_writes: Vec::new(),
        edge_changes: Vec::new(),
        status_changes: Vec::new(),
        events: vec![neural_stream_memory_ir_store_core::store::EventChange {
            event_identity: derive("event"),
            kind,
        }],
        mode,
        authority: super::super::simulator::persistence::repository_authority(),
        current_time: Some(150),
    };
    debug_assert_ne!(request.new_epoch_identity, expected_parent);
    request
}

type Claimed = (
    neural_stream_memory_ir_store_core::store::TransactionRequest,
    Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
);

/// The claim write, its evidence edges, and its active status.
fn claim_request(
    evidence: &[(
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        String,
    )],
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    selected: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<Claimed, super::super::Error> {
    let mode = neural_stream_memory_ir_store_core::store::TransactionMode::Commit;
    let mut request = transaction("claim-commit", parent, mode);
    let claim = super::artifact_id(super::CLAIM_ARTIFACT)?;
    request
        .artifact_writes
        .push(neural_stream_memory_ir_store_core::store::ArtifactRecord {
            artifact_id: claim.clone(),
            content_identity: selected,
            is_evidence: false,
        });
    let mut edges = Vec::with_capacity(evidence.len());
    for (_content, name) in evidence {
        let edge = neural_stream_memory_ir_planner_core::DependencyEdge {
            source: super::artifact_id(name)?,
            target: claim.clone(),
            relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        };
        request
            .edge_changes
            .push(neural_stream_memory_ir_store_core::store::EdgeChange {
                source: edge.source.clone(),
                target: edge.target.clone(),
                relation: edge.relation,
                mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Add,
            });
        edges.push(edge);
    }
    request
        .status_changes
        .push(neural_stream_memory_ir_store_core::store::StatusChange {
            artifact_id: claim,
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        });
    debug_assert_eq!(edges.len(), request.edge_changes.len());
    debug_assert_eq!(request.artifact_writes.len(), 1);
    Ok((request, edges))
}

/// Commit the resolved claim and its evidence edges atomically.
pub(super) fn commit(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    if let Some(denial) = super::admit(run, host, "repository-commit") {
        return Ok(super::Step::Denied(denial));
    }
    let resolution = run
        .context
        .resolution
        .as_ref()
        .ok_or(super::super::Error::Fixture("resolution"))?;
    let selected = resolution
        .effect
        .selected_claim
        .ok_or(super::super::Error::Fixture("selected claim"))?;
    let parent = if run.control == super::Control::StaleParent {
        super::super::epoch(99)
    } else {
        host.state.active_epoch.identity()
    };
    let (request, edges) = claim_request(&run.context.evidence, parent, selected)?;
    run.context.edges = edges;
    run.context.parent_epoch = Some(host.state.active_epoch.identity());
    run.context.commit_request = Some(request.clone());
    let publication = request.new_epoch_identity;
    debug_assert_ne!(publication, parent);
    let receipt = match crate::commit::execute_transaction(
        host,
        request,
        super::super::simulator::persistence::repository_policy(),
        &[],
    ) {
        Ok(crate::commit::ExecutionOutcome::Observed(receipt)) => receipt,
        Ok(crate::commit::ExecutionOutcome::Replay(prior)) => {
            return Ok(super::Step::Denied(format!("commit:replay:{prior:?}")));
        }
        Err(error) => return Ok(super::Step::Denied(format!("commit:{error:?}"))),
    };
    if receipt.status != crate::commit::ExecutionStatus::Published {
        return Ok(super::Step::Interrupted(format!(
            "commit:{:?}",
            receipt.status
        )));
    }
    debug_assert_eq!(host.state.active_epoch.identity(), publication);
    run.context.committed_epoch = Some(publication);
    let output = super::super::bind(
        "neural-stream.pilot-commit.v1",
        &[
            publication.content_identity(),
            super::super::Domain("receipt").named(&receipt.receipt_blake3),
        ],
    );
    Ok(super::observed(
        [
            selected,
            output,
            super::super::simulator::persistence::repository_policy().policy_identity,
            super::super::simulator::persistence::repository_authority().decision_identity,
        ],
        format!(
            "status={:?} phases={}",
            receipt.status,
            receipt.observed_phases.join(",")
        ),
    ))
}

fn scope()
-> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, super::super::Error> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "scope",
        super::super::simulator::runtime::SCOPE,
    )
    .map_err(|_error| super::super::Error::Fixture("scope"))
}

/// Query the committed snapshot through the authoritative adapter.
pub(super) fn query(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    if let Some(denial) = super::admit(run, host, "repository-read") {
        return Ok(super::Step::Denied(denial));
    }
    let committed = run
        .context
        .committed_epoch
        .ok_or(super::super::Error::Fixture("committed epoch"))?;
    let epoch = if run.control == super::Control::StaleQuery {
        run.context
            .parent_epoch
            .ok_or(super::super::Error::Fixture("parent epoch"))?
    } else {
        committed
    };
    let request = query_request(epoch)?;
    let policy = QUERY_POLICY;
    let response =
        match crate::query::execute(host, request, policy, crate::query::Source::Authoritative) {
            Ok(response) => response,
            Err(error) => return Ok(super::Step::Denied(format!("query:{error:?}"))),
        };
    debug_assert_eq!(response.page.binding.epoch, epoch);
    debug_assert!(!response.receipt.relevance_verified);
    let results = super::super::Domain("neural-stream.pilot-query-results.v1")
        .named(&response.receipt.results_blake3);
    let detail = format!(
        "records={} epoch={}",
        response.page.records.len(),
        response.receipt.epoch_blake3
    );
    run.context.records = response.page.records;
    run.context.results = Some(results);
    Ok(super::observed(
        [
            epoch.content_identity(),
            results,
            policy.identity,
            super::super::id(0x62),
        ],
        detail,
    ))
}

const QUERY_POLICY: neural_stream_memory_ir_query_core::query::Policy =
    neural_stream_memory_ir_query_core::query::Policy {
        identity: super::super::id(0x64),
        ordering_identity: super::super::id(0x65),
        max_families: 4,
        max_statuses: 4,
        max_fields: 4,
        max_authority_scopes: 4,
        max_page_items: 8,
        max_total_items: 16,
        max_scan_items: 32,
    };

fn query_request(
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<neural_stream_memory_ir_query_core::query::Request, super::super::Error> {
    debug_assert!(!super::super::is_zero(epoch.content_identity()));
    let fields = super::super::simulator::runtime::FIELDS.to_vec();
    let request = neural_stream_memory_ir_query_core::query::Request {
        repository_identity: super::super::id(0x60),
        epoch,
        principal_identity: super::super::id(0x61),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: super::super::id(0x62),
            principal_identity: super::super::id(0x61),
            can_read: true,
            allowed_scopes: vec![scope()?],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            allowed_fields: fields.clone(),
            observed_at: 100,
            valid_until: 200,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: super::super::id(0x63),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            ],
            scope: scope()?,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(50),
                until: Some(250),
            },
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            fields,
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 8,
            total_items: 16,
        },
        policy_identity: super::super::id(0x64),
        continuation: None,
        current_time: Some(110),
    };
    debug_assert_eq!(request.policy_identity, QUERY_POLICY.identity);
    debug_assert!(request.bounds.total_items <= QUERY_POLICY.max_total_items);
    Ok(request)
}
