// r[verify summary_zoom.invalidation.source_bytes_change_beneath_a_summary]
#[test]
fn newer_epoch_supersession_blocks_node_but_retained_historical_read_remains_bound()
-> super::super::fixture::TestResult<()> {
    let (mut host, mut node, mut source, policy, artifact) =
        super::published_with(Some("source-a"))?;
    let historical_node = node.clone();
    let historical_source = source.clone();
    super::invalidation::newer_epoch(&mut host, &mut node, &mut source)?;
    let old = host.source_records[0].artifact_id.clone();
    let successor = neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-a2")
        .map_err(|_| "successor id")?;
    let mut new_record = host.source_records[0].clone();
    new_record.artifact_id = successor.clone();
    new_record.content_identity = super::super::super::support::id(83);
    host.read_epoch_sources.push(new_record);
    host.graph_edges
        .push(neural_stream_memory_ir_planner_core::DependencyEdge {
            source: successor,
            target: old,
            relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        });
    let before = host.source_reads;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(node, source, policy, &artifact, None),
        )
        .map_err(|_| "newer denial audit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before);
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(historical_node, historical_source, policy, &artifact, None),
        )
        .map_err(|_| "historical audit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { .. }
    ));
    Ok(())
}

// r[verify summary_zoom.invalidation.one_child_is_retracted]
#[test]
fn repository_graph_and_manifest_plan_only_changed_dependents()
-> super::super::fixture::TestResult<()> {
    let (mut host, node, _, policy, artifact) = super::published()?;
    let cache = neural_stream_memory_ir_contracts_core::ArtifactId::parse("cached-projection")
        .map_err(|_| "cache id")?;
    let root = host.source_records[0].artifact_id.clone();
    let sibling = host.source_records[1].artifact_id.clone();
    let mut versions = super::invalidation::graph_versions(&host);
    versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: cache.clone(),
            content: super::super::super::support::id(87),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Cache,
        },
    );
    host.graph_versions = Some(versions);
    host.graph_lineages = vec![
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: artifact.clone(),
            dependent: cache.clone(),
        },
    ];
    host.graph_witnesses = vec![
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: cache.clone(),
            children: vec![artifact.clone()],
        },
    ];
    let plan =
        neural_stream_memory_ir_query_core::query::plan(node, policy).map_err(|_| "query plan")?;
    let affected = neural_stream_memory_ir_shell::summary_zoom::invalidation::plan_affected(
        &mut host, &plan, &root,
    )
    .map_err(|_| "dependent closure")?;
    assert_eq!(affected.retracted_artifact, root);
    assert_eq!(affected.steps.len(), 2);
    assert!(
        affected
            .steps
            .iter()
            .any(|step| step.artifact_id == artifact)
    );
    assert!(affected.steps.iter().any(|step| step.artifact_id == cache));
    assert!(
        !affected
            .steps
            .iter()
            .any(|step| step.artifact_id == sibling)
    );
    host.graph_omit_child = Some(sibling.clone());
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::invalidation::plan_affected(
            &mut host, &plan, &sibling,
        )
        .is_err()
    );
    host.graph_omit_child = None;
    host.graph_lineages.clear();
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::invalidation::plan_affected(
            &mut host, &plan, &root,
        )
        .is_err()
    );
    Ok(())
}

// r[verify summary_zoom.invalidation.source_bytes_change_beneath_a_summary]
#[test]
fn cached_page_rechecks_supersession_and_raw_content_before_source_exposure()
-> super::super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = super::published()?;
    let cursor = super::first_cursor(&mut host, &node, &source, policy, &artifact)?;
    let before_reads = host.source_reads;
    let old = host.source_records[0].clone();
    let replacement = neural_stream_memory_ir_contracts_core::ArtifactId::parse("replacement")
        .map_err(|_| "replacement artifact")?;
    let mut versions = super::invalidation::graph_versions(&host);
    versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: replacement.clone(),
            content: super::super::super::support::id(44),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
        },
    );
    host.graph_versions = Some(versions);
    host.graph_edges
        .push(neural_stream_memory_ir_planner_core::DependencyEdge {
            source: replacement,
            target: old.artifact_id,
            relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        });
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(
                node.clone(),
                source.clone(),
                policy,
                &artifact,
                Some(cursor.clone())
            )
        )
        .map_err(|_| "audit supersession")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before_reads);
    host.graph_edges.clear();
    host.graph_versions.as_mut().ok_or("versions")?[0].content =
        super::super::super::support::id(45);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            super::request(node, source, policy, &artifact, Some(cursor))
        )
        .map_err(|_| "audit raw edit")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before_reads);
    assert_eq!(host.source_bytes[0], b"alpha");
    Ok(())
}

// r[verify summary_zoom.invalidation.one_child_is_retracted]
#[test]
fn retraction_and_missing_graph_deny_cached_page_not_original_bytes()
-> super::super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = super::published()?;
    let cursor = super::first_cursor(&mut host, &node, &source, policy, &artifact)?;
    host.graph_versions = Some(super::invalidation::graph_versions(&host));
    host.graph_versions.as_mut().ok_or("versions")?[0].status =
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let second = || {
        super::request(
            node.clone(),
            source.clone(),
            policy,
            &artifact,
            Some(cursor.clone()),
        )
    };
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, second())
            .map_err(|_| "audit retraction")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    host.graph_versions = None;
    host.graph_missing = true;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, second())
            .map_err(|_| "audit missing graph")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    host.graph_missing = false;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(&mut host, second())
            .map_err(|_| "historical bytes available")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { .. }
    ));
    assert_eq!(host.source_bytes[0], b"alpha");
    assert!(host.graph_reads >= 4);
    Ok(())
}
