#[path = "denial.rs"]
mod denial;

pub(super) fn request(
    host: &super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Request, &'static str> {
    let mut image = super::super::super::support::request()?.image;
    image.current_time = source.current_time;
    image.authority.observed_at = 100;
    image.authority.valid_until = 200;
    let prototype = image.candidates[0].clone();
    let mut ordered: Vec<_> = host.source_records.iter().collect();
    ordered.sort_by(|a, b| {
        (a.content_identity, &a.artifact_id).cmp(&(b.content_identity, &b.artifact_id))
    });
    image.candidates = ordered
        .into_iter()
        .map(|row| {
            let mut item = prototype.clone();
            item.artifact_id = row.artifact_id.clone();
            item.content_identity = row.content_identity;
            item.valid_time = row.valid_time;
            item.status = row.status;
            item.family = row.family;
            item.scope = row.scope.clone();
            item.sensitivity = row.sensitivity;
            item.conflict = neural_stream_memory_ir_image_core::image::ConflictState::None;
            item
        })
        .collect();
    let request = neural_stream_memory_ir_core::summary_zoom::Request {
        epoch: Some(source.epoch),
        query: source.clone(),
        query_policy: policy,
        as_of_record_time: 100,
        image,
        image_policy: super::super::super::support::image_policy(),
    };
    debug_assert_eq!(request.query.current_time, request.image.current_time);
    debug_assert_eq!(request.image.candidates.len(), host.source_records.len());
    Ok(request)
}

pub(super) struct Bound {
    request: neural_stream_memory_ir_core::summary_zoom::Request,
    bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    node: neural_stream_memory_ir_query_core::query::Request,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    root_index: u32,
    view: neural_stream_memory_ir_shell::summary_zoom::coverage::View,
}

fn authorized_view(
    host: &mut super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
) -> Result<
    (
        Bound,
        neural_stream_memory_ir_core::summary_zoom::coverage::Plan,
    ),
    &'static str,
> {
    let request = request(host, source, policy)?;
    let bounds = neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
        depth_count: 2,
        fanout_count: 2,
        leaf_count: 2,
        context_tokens: 50,
        total_work_count: 8,
    };
    let view = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        host,
        request.clone(),
        bounds,
    )
    .map_err(|_| "coverage")?
    .view;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        ref epoch,
        ref nodes,
        ref roots,
    } = view
    else {
        return Err("authorized source tree");
    };
    assert_eq!(*epoch, source.epoch);
    assert_eq!(roots.as_slice(), &[2]);
    assert_eq!(nodes[2].children.as_slice(), &[0, 1]);
    let plan = super::super::super::coverage::take_audit()?;
    assert_eq!(plan.nodes, *nodes);
    let mut node = source.clone();
    node.epoch = super::super::super::support::epoch(22);
    node.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    node.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("generated-a")
        .map_err(|_| "artifact")?;
    let root_index = roots[0];
    Ok((
        Bound {
            request,
            bounds,
            node,
            artifact,
            root_index,
            view,
        },
        plan,
    ))
}

fn assert_rotated_authority_binding(
    host: &mut super::super::super::ingestion_support::TestHost,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    bound: &Bound,
    published: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    rotated: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), &'static str> {
    // Immutable generation authority differs from the fresh read decision.
    assert_ne!(rotated, bound.request.query.authority.decision_identity);
    let mut projection = bound.request.clone();
    projection.query.authority.decision_identity = rotated;
    projection.image.authority.decision_identity = rotated;
    let mut node = bound.node.clone();
    node.authority.decision_identity = rotated;
    let mut renewed_source = bound.request.query.clone();
    renewed_source.authority.decision_identity = rotated;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
            host,
            neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
                request: projection,
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: node,
                node_policy: policy,
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: renewed_source,
                    policy,
                },
                artifact: &bound.artifact,
            },
        )
        .map_err(|_| "rotated authority still binds immutable candidate")?,
        *published
    );
    Ok(())
}

fn assert_current_epoch_historical_binding(
    host: &mut super::super::super::ingestion_support::TestHost,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    bound: &Bound,
    published: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    rotated: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), &'static str> {
    host.expose_sources_at_node_epoch = true;
    let mut current_projection = bound.request.clone();
    current_projection.epoch = Some(bound.node.epoch);
    current_projection.query.epoch = bound.node.epoch;
    current_projection.query.authority.decision_identity = rotated;
    current_projection.image.authority.decision_identity = rotated;
    current_projection.as_of_record_time = 110;
    let mut current_node = bound.node.clone();
    current_node.authority.decision_identity = rotated;
    let mut historical_source = bound.request.query.clone();
    historical_source.authority.decision_identity = rotated;
    let current_view = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        host,
        current_projection.clone(),
        bound.bounds,
    )
    .map_err(|_| "current coverage query")?;
    assert!(matches!(
        current_view.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { .. }
    ));
    let current_inspected = neural_stream_memory_ir_shell::summary_zoom::inspect(
        host,
        current_node.clone(),
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: historical_source.clone(),
            policy,
        },
        &bound.artifact,
    )
    .map_err(|_| "current inspect")?;
    assert_eq!(current_inspected, *published);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
            host,
            neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
                request: current_projection,
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: current_node,
                node_policy: policy,
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: historical_source,
                    policy,
                },
                artifact: &bound.artifact,
            },
        )
        .map_err(|_| "current epoch binds verified historical candidate")?,
        *published
    );
    host.expose_sources_at_node_epoch = false;
    Ok(())
}

pub(super) fn assert_published_binding(
    host: &mut super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    published: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<Bound, &'static str> {
    let (bound, mut plan) = authorized_view(host, source, policy)?;
    let accepted = neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
        host,
        neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
            request: bound.request.clone(),
            bounds: bound.bounds,
            group_index: bound.root_index,
            node_request: bound.node.clone(),
            node_policy: policy,
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy,
            },
            artifact: &bound.artifact,
        },
    )
    .map_err(|_| "published inspect and bind")?;
    assert_eq!(accepted, *published);
    let rotated = super::super::super::support::id(9);
    assert_rotated_authority_binding(host, policy, &bound, published, rotated)?;
    assert_current_epoch_historical_binding(host, policy, &bound, published, rotated)?;
    assert!(!plan.nodes[2].children.is_empty());
    plan.nodes[2].children.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
            &plan,
            bound.root_index,
            &accepted,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    Ok(bound)
}

pub(super) fn assert_binding_denials(
    host: &mut super::super::super::ingestion_support::TestHost,
    source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    bound: Bound,
) -> Result<(), &'static str> {
    denial::assert_tampered_request_denied(host, &source, policy, &bound)?;
    denial::assert_hidden_source_blocks_binding(denial::HiddenSource {
        host: &mut *host,
        projection: &bound.request,
        bounds: bound.bounds,
        node: &bound.node,
        source: &source,
        policy,
        artifact: &bound.artifact,
        root_index: bound.root_index,
        expected: bound.view,
    })?;
    assert_eq!(host.source_records.len(), 2);
    host.read_manifest_override = Some(vec![1, 2, 3]);
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
            host,
            neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
                request: bound.request,
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: bound.node,
                node_policy: policy,
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source,
                    policy,
                },
                artifact: &bound.artifact,
            },
        )
        .is_err()
    );
    Ok(())
}

struct BindAttempt<'a> {
    bound: &'a Bound,
    projection: neural_stream_memory_ir_core::summary_zoom::Request,
    bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    group_index: u32,
    node_request: neural_stream_memory_ir_query_core::query::Request,
    node_policy: neural_stream_memory_ir_query_core::query::Policy,
    source_request: neural_stream_memory_ir_query_core::query::Request,
    source_policy: neural_stream_memory_ir_query_core::query::Policy,
}

fn bind_attempt(
    host: &mut super::super::super::ingestion_support::TestHost,
    attempt: BindAttempt<'_>,
) -> Result<
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
> {
    neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
        host,
        neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
            request: attempt.projection,
            bounds: attempt.bounds,
            group_index: attempt.group_index,
            node_request: attempt.node_request,
            node_policy: attempt.node_policy,
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: attempt.source_request,
                policy: attempt.source_policy,
            },
            artifact: &attempt.bound.artifact,
        },
    )
}

fn published_context() -> Result<
    (
        super::super::super::ingestion_support::TestHost,
        neural_stream_memory_ir_query_core::query::Request,
        neural_stream_memory_ir_query_core::query::Policy,
    ),
    &'static str,
> {
    let (mut host, _, source, mut policy, candidate) = super::super::fixture::sample()?;
    policy.max_scan_items = 3;
    for record in &mut host.source_records {
        record.valid_time.until = Some(200);
    }
    host.model_output = b"candidate synthesis, not verified truth".to_vec();
    let outcome = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::helpers::invocation(super::super::helpers::template()),
            intent: super::super::helpers::intent_for(
                "generated-a",
                super::super::super::support::epoch(2),
                22,
            )?,
        },
    )
    .map_err(|_| "publish binding fixture")?;
    let neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Published {
        receipt, ..
    } = outcome
    else {
        return Err("binding fixture publication");
    };
    assert!(receipt.persisted);
    Ok((host, source, policy))
}

// An unlocated exclusion blocks binding before canonical candidate readback.
#[test]
fn unlocated_exclusion_blocks_binding_before_candidate_read()
-> super::super::super::support::TestResult {
    let (mut host, mut source, mut policy) = published_context()?;
    let source_for_inspect = source.clone();
    let source_policy_for_inspect = policy;
    let mut third = super::super::super::support::record("source-c", 1)?;
    third.content_identity = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(b"gamma").as_bytes(),
    );
    third.available_fields = source.filters.fields.clone();
    third.valid_time.from = None;
    third.valid_time.until = Some(200);
    third.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    host.source_records.push(third);
    host.source_bytes.push(b"gamma".to_vec());
    source.bounds.page_items = 3;
    source.bounds.total_items = 3;
    policy.max_page_items = 3;
    policy.max_total_items = 3;
    policy.max_scan_items = 3;
    let mut projection = request(&host, &source, policy)?;
    projection
        .image
        .candidates
        .retain(|candidate| candidate.artifact_id.as_str() != "source-c");
    let bounds = neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
        depth_count: 2,
        fanout_count: 2,
        leaf_count: 2,
        context_tokens: 50,
        total_work_count: 8,
    };
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        projection.clone(),
        bounds,
    )
    .map_err(|_| "coverage")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        epoch,
        nodes,
        roots,
    } = response.view
    else {
        return Err("authorized source tree with unknown exclusion");
    };
    assert_eq!(roots.as_slice(), &[2]);
    assert_eq!(nodes[2].children.as_slice(), &[0, 1]);
    let plan = super::super::super::coverage::take_audit()?;
    assert_eq!(plan.nodes, nodes);
    assert!(
        plan.exclusions
            .iter()
            .any(|excluded| excluded.chronology.is_none())
    );
    let mut node = source.clone();
    node.epoch = super::super::super::support::epoch(22);
    node.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    node.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("generated-a")
        .map_err(|_| "artifact")?;
    let root_index = roots[0];
    let bound = Bound {
        request: projection,
        bounds,
        node,
        artifact,
        root_index,
        view: neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
            epoch,
            nodes,
            roots,
        },
    };
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection: bound.request.clone(),
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: bound.node.clone(),
                node_policy: policy,
                source_request: source_for_inspect,
                source_policy: source_policy_for_inspect,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// Query truncation blocks binding before candidate readback.
#[test]
fn truncated_query_blocks_binding_before_candidate_read() -> super::super::super::support::TestResult
{
    let (mut host, source, policy) = published_context()?;
    let (bound, _) = authorized_view(&mut host, &source, policy)?;
    let mut projection = bound.request.clone();
    projection.query.bounds.page_items = 1;
    projection.query.bounds.total_items = 2;
    projection.image.candidates.truncate(1);
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection,
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: bound.node.clone(),
                node_policy: policy,
                source_request: source.clone(),
                source_policy: policy,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// Coverage-budget truncation blocks binding before candidate readback.
#[test]
fn coverage_truncation_blocks_binding_before_candidate_read()
-> super::super::super::support::TestResult {
    let (mut host, source, policy) = published_context()?;
    let (bound, _) = authorized_view(&mut host, &source, policy)?;
    let mut bounds = bound.bounds;
    bounds.leaf_count = 1;
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection: bound.request.clone(),
                bounds,
                group_index: bound.root_index,
                node_request: bound.node.clone(),
                node_policy: policy,
                source_request: source.clone(),
                source_policy: policy,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// The node read principal must be the principal whose projection is bound.
#[test]
fn node_principal_must_match_the_projection_before_candidate_read()
-> super::super::super::support::TestResult {
    let (mut host, source, policy) = published_context()?;
    let (bound, _) = authorized_view(&mut host, &source, policy)?;
    let mut node = bound.node.clone();
    let other_principal = super::super::super::support::id(99);
    node.principal_identity = other_principal;
    node.authority.principal_identity = other_principal;
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection: bound.request.clone(),
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: node,
                node_policy: policy,
                source_request: source.clone(),
                source_policy: policy,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// Original-source inspection must use the projection's policy identity.
#[test]
fn source_policy_must_match_projection_before_candidate_read()
-> super::super::super::support::TestResult {
    let (mut host, source, policy) = published_context()?;
    let (bound, _) = authorized_view(&mut host, &source, policy)?;
    let mut source_request = source.clone();
    let mut source_policy = policy;
    let other_policy = super::super::super::support::id(98);
    source_request.policy_identity = other_policy;
    source_policy.identity = other_policy;
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection: bound.request.clone(),
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: bound.node.clone(),
                node_policy: policy,
                source_request,
                source_policy,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, reads_before);
    Ok(())
}

// An invalid group index must preserve bind_candidate's rejection.
#[test]
fn invalid_group_binding_result_is_not_discarded() -> super::super::super::support::TestResult {
    let (mut host, source, policy) = published_context()?;
    let (bound, _) = authorized_view(&mut host, &source, policy)?;
    let reads_before = host.content_reads;
    assert!(matches!(
        bind_attempt(
            &mut host,
            BindAttempt {
                bound: &bound,
                projection: bound.request.clone(),
                bounds: bound.bounds,
                group_index: u32::MAX,
                node_request: bound.node.clone(),
                node_policy: policy,
                source_request: source.clone(),
                source_policy: policy,
            },
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert!(host.content_reads > reads_before);
    Ok(())
}
