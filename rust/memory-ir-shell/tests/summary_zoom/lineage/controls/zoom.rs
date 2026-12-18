use neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort;

#[path = "zoom/cache.rs"]
mod cache;
#[path = "zoom/custody.rs"]
pub(crate) mod custody;
#[path = "zoom/denials.rs"]
mod denials;
#[path = "zoom/invalidation.rs"]
mod invalidation;
#[path = "zoom/retention.rs"]
pub(crate) mod retention;

impl neural_stream_memory_ir_shell::summary_zoom::zoom::AuditPort
    for super::super::ingestion_support::TestHost
{
    fn record_zoom(
        &mut self,
        audit: &neural_stream_memory_ir_shell::summary_zoom::zoom::Audit<'_>,
    ) -> Result<(), neural_stream_memory_ir_shell::summary_zoom::lineage::Error> {
        if self.atomic_fails {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        if audit.admitted {
            assert_eq!(
                audit.leaves.len(),
                usize::from(audit.bounds.page_items_count)
            );
            assert_eq!(
                audit.candidate.map(|node| node.epoch),
                Some(audit.source_epoch)
            );
        }
        Ok(())
    }
}

pub(crate) fn published() -> super::fixture::TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_contracts_core::ArtifactId,
)> {
    published_with(None)
}

fn published_with(
    only: Option<&str>,
) -> super::fixture::TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_contracts_core::ArtifactId,
)> {
    let (mut host, admission, source, policy, candidate) = super::fixture::sample_source(only)?;
    let artifact = admission.command.artifact_id.clone();
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        admission,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admit candidate")?;
    assert_eq!(candidate.epoch, source.epoch);
    assert_eq!(host.canonical.len(), 1);
    let mut node = source.clone();
    node.epoch = super::super::support::epoch(22);
    node.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    node.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    node.authority.decision_identity = super::super::support::id(9);
    let mut source = source;
    source.authority.decision_identity = super::super::support::id(9);
    Ok((host, node, source, policy, artifact))
}

pub(crate) const fn request<'a>(
    node: neural_stream_memory_ir_query_core::query::Request,
    source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    continuation: Option<neural_stream_memory_ir_core::summary_zoom::zoom::Cursor>,
) -> neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'a> {
    neural_stream_memory_ir_shell::summary_zoom::zoom::Request {
        node_request: node,
        node_policy: policy,
        source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        artifact,
        bounds: neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
            page_items_count: 1,
            page_bytes: 5,
            total_work_bytes: 2u64.saturating_mul(
                neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
            ),
        },
        continuation,
    }
}

fn first_cursor(
    host: &mut super::super::ingestion_support::TestHost,
    node: &neural_stream_memory_ir_query_core::query::Request,
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> super::fixture::TestResult<neural_stream_memory_ir_core::summary_zoom::zoom::Cursor> {
    let first = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        host,
        request(node.clone(), source.clone(), policy, artifact, None),
    )
    .map_err(|_| "first page audit")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        continuation: Some(cursor),
        ..
    } = first
    else {
        return Err("first page cursor");
    };
    Ok(cursor)
}

// r[verify summary_zoom.zoom.authorized_source_zoom]
// r[verify summary_zoom.zoom.active_epoch_changes_during_paging]
#[test]
fn pages_return_exact_spans_from_retained_epoch_without_duplicate_source_reads()
-> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let first = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        request(node.clone(), source.clone(), policy, &artifact, None),
    )
    .map_err(|_| "audit first")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        epoch,
        spans,
        continuation: Some(cursor),
    } = first
    else {
        return Err("first bounded page");
    };
    assert_eq!(epoch, super::super::support::epoch(2));
    assert_eq!(spans[0].bytes, b"alpha");
    assert_eq!(host.source_reads, 4);
    host.state.active_epoch = neural_stream_memory_ir_store_core::store::Epoch::bind(
        super::super::support::epoch(99),
        Some(super::super::support::epoch(22)),
        super::super::support::id(30),
        super::super::support::id(31),
        super::super::support::id(32),
    );
    let mut node = node;
    let mut source = source;
    node.authority.decision_identity = super::super::support::id(10);
    source.authority.decision_identity = super::super::support::id(10);
    let second = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        request(node, source, policy, &artifact, Some(cursor)),
    )
    .map_err(|_| "audit second")?;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        epoch,
        spans,
        continuation: None,
    } = second
    else {
        return Err("second bounded page");
    };
    assert_eq!(epoch, super::super::support::epoch(2));
    assert_eq!(spans[0].bytes, b"beta");
    assert_eq!(host.source_reads, 6);
    Ok(())
}

// r[verify summary_zoom.zoom.permission_expires_between_pages]
#[test]
fn tampered_boundary_epoch_and_filters_cannot_replay() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let cursor = first_cursor(&mut host, &node, &source, policy, &artifact)?;
    let mut replay = cursor.clone();
    replay.next_index = 0;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(
                node.clone(),
                source.clone(),
                policy,
                &artifact,
                Some(replay)
            )
        )
        .map_err(|_| "audit cursor")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    let mut wrong_epoch = source.clone();
    wrong_epoch.epoch = super::super::support::epoch(99);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(
                node.clone(),
                wrong_epoch,
                policy,
                &artifact,
                Some(cursor.clone())
            )
        )
        .map_err(|_| "audit epoch")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    let mut wrong_filter = source.clone();
    wrong_filter.filters.identity = super::super::support::id(19);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(
                node.clone(),
                wrong_filter,
                policy,
                &artifact,
                Some(cursor.clone())
            )
        )
        .map_err(|_| "audit filter")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(())
}

// r[verify summary_zoom.zoom.permission_expires_between_pages]
#[test]
fn changed_limits_order_and_source_poison_deny() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let cursor = first_cursor(&mut host, &node, &source, policy, &artifact)?;
    let mut wrong_budget = request(
        node.clone(),
        source.clone(),
        policy,
        &artifact,
        Some(cursor.clone()),
    );
    wrong_budget.bounds.page_bytes = 4;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, wrong_budget)
            .map_err(|_| "audit budget")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    let mut wrong_order = request(
        node.clone(),
        source.clone(),
        policy,
        &artifact,
        Some(cursor.clone()),
    );
    wrong_order.node_policy.ordering_identity = super::super::support::id(20);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, wrong_order)
            .map_err(|_| "audit order")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    let mut too_small = request(node.clone(), source.clone(), policy, &artifact, None);
    too_small.bounds.total_work_bytes = 1_048_576;
    let before_reads = host.source_reads;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, too_small)
            .map_err(|_| "audit work")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before_reads);
    host.source_bytes[1].push(0);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(node, source, policy, &artifact, Some(cursor))
        )
        .map_err(|_| "audit poison")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(())
}

fn assert_unavailable_before_zoom_reads(
    host: &mut super::super::ingestion_support::TestHost,
    request: neural_stream_memory_ir_shell::summary_zoom::zoom::Request<'_>,
) -> super::fixture::TestResult<()> {
    let before = (
        host.query_epochs.len(),
        host.content_reads,
        host.source_reads,
    );
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(host, request)
            .map_err(|_| "audit preflight denial")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(
        (
            host.query_epochs.len(),
            host.content_reads,
            host.source_reads,
        ),
        before
    );
    Ok(())
}

// Pins each independent invalid source-page budget before repository or source reads.
#[test]
fn invalid_zoom_bounds_are_refused_before_inspection() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let limit = neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES;
    let mut no_items = request(node.clone(), source.clone(), policy, &artifact, None);
    no_items.bounds.page_items_count = 0;
    let mut no_page_bytes = request(node.clone(), source.clone(), policy, &artifact, None);
    no_page_bytes.bounds.page_bytes = 0;
    let mut insufficient_work = request(node.clone(), source.clone(), policy, &artifact, None);
    insufficient_work.bounds.total_work_bytes = limit - 1;
    let mut excessive_work = request(node.clone(), source.clone(), policy, &artifact, None);
    excessive_work.bounds.total_work_bytes = 64 * limit + 1;
    let mut page_larger_than_work = request(node, source, policy, &artifact, None);
    page_larger_than_work.bounds.page_bytes = page_larger_than_work
        .bounds
        .total_work_bytes
        .saturating_add(1);

    for invalid in [
        no_items,
        no_page_bytes,
        insufficient_work,
        excessive_work,
        page_larger_than_work,
    ] {
        assert_unavailable_before_zoom_reads(&mut host, invalid)?;
    }
    Ok(())
}

// Pins inclusive page/work limits at the exact minimum and maximum boundaries.
#[test]
fn zoom_bounds_accept_exact_work_and_page_edges() -> super::fixture::TestResult<()> {
    let limit = neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES;
    let (mut minimum_host, node, source, policy, artifact) = published_with(Some("source-a"))?;
    let mut minimum = request(node, source, policy, &artifact, None);
    minimum.bounds.total_work_bytes = limit;
    minimum.bounds.page_bytes = limit;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        spans: minimum_spans,
        ..
    } = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut minimum_host, minimum)
        .map_err(|_| "audit exact minimum")?
    else {
        return Err("exact minimum and equal page budget are accepted");
    };
    assert_eq!(minimum_spans.len(), 1);
    assert_eq!(minimum_spans[0].bytes, b"alpha");

    let (mut maximum_host, node, source, policy, artifact) = published_with(Some("source-a"))?;
    let mut maximum = request(node, source, policy, &artifact, None);
    maximum.bounds.total_work_bytes = 64 * limit;
    let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
        spans: maximum_spans,
        ..
    } = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut maximum_host, maximum)
        .map_err(|_| "audit exact maximum")?
    else {
        return Err("exact maximum work budget is accepted");
    };
    assert_eq!(maximum_spans.len(), 1);
    assert_eq!(maximum_spans[0].bytes, b"alpha");
    Ok(())
}

// Pins that one principal cannot combine the node and source authority of another.
#[test]
fn different_node_and_source_principals_are_refused_before_inspection()
-> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let mut request = request(node, source, policy, &artifact, None);
    let other_principal = super::super::support::id(90);
    request.node_request.principal_identity = other_principal;
    request.node_request.authority.principal_identity = other_principal;
    assert_unavailable_before_zoom_reads(&mut host, request)
}

// Pins the candidate's immutable policy binding against a separately valid query policy.
#[test]
fn candidate_policy_must_match_the_source_query_policy() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let mut request = request(node, source, policy, &artifact, None);
    let other_identity = super::super::support::id(91);
    request.node_request.policy_identity = other_identity;
    request.node_policy.identity = other_identity;
    request.source.request.policy_identity = other_identity;
    request.source.policy.identity = other_identity;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, request)
            .map_err(|_| "audit source policy")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(())
}
