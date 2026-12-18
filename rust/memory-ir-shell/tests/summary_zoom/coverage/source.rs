fn identity(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

// A source from a different epoch cannot occupy the queried snapshot's leaf.
#[test]
fn source_epoch_must_match_the_query_snapshot() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.source_epoch_override = Some(super::super::support::epoch(99));
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "source snapshot mismatch")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// A source observation must repeat the exact content identity on its query row.
#[test]
fn source_identity_must_match_the_queried_record() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.source_content_identity_override = Some(identity(b"other source identity"));
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "source identity mismatch")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// Empty bytes never constitute an admitted raw span, even with their true digest.
#[test]
fn empty_source_span_is_not_coverage() -> super::super::support::TestResult {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.source_bytes[0].clear();
    host.source_records[0].content_identity = identity(&[]);
    super::select_image_candidates(&host, &mut request)?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "empty source span")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// The maximum source-byte length is inclusive.
#[test]
fn exact_source_byte_limit_is_inclusive() -> super::super::support::TestResult {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let bytes = vec![b'x'; 1_048_576];
    host.source_records[0].content_identity = identity(&bytes);
    host.source_bytes[0] = bytes;
    super::select_image_candidates(&host, &mut request)?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "inclusive source byte limit")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { nodes, .. } =
        response.view
    else {
        return Err("source at the maximum byte length remains covered");
    };
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        nodes[0].leaf.as_ref().map(|leaf| leaf.end_bytes),
        Some(1_048_576)
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// Source bytes above the maximum cannot become coverage.
#[test]
fn source_above_byte_limit_is_not_coverage() -> super::super::support::TestResult {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let bytes = vec![b'x'; 1_048_577];
    host.source_records[0].content_identity = identity(&bytes);
    host.source_bytes[0] = bytes;
    host.ignore_source_limit = true;
    super::select_image_candidates(&host, &mut request)?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "oversized source span")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// Matching bytes are rehashed before their leaf identity is admitted.
#[test]
fn source_digest_must_match_the_returned_bytes() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.source_bytes[0] = b"tampered bytes".to_vec();
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "source digest mismatch")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// A source withdrawn after its read is removed before the plan is completed.
#[test]
fn source_withdrawn_after_read_is_removed_from_coverage() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.withdraw_after_source_read = true;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "withdrawn source projection")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// Records without admitted leaves are not subjected to leaf rechecks.
#[test]
fn unselected_records_are_not_rechecked_as_admitted_leaves() -> super::super::support::TestResult {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    request.image.budget.context_tokens = 1;
    for candidate in &mut request.image.candidates {
        candidate.context_tokens = if candidate.artifact_id.as_str() == "source-a" {
            1
        } else {
            2
        };
    }
    host.fail_current_source_after_read = Some("source-b".to_string());
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "unselected record is not rechecked")?;
    assert!(matches!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { .. }
    ));
    assert_eq!(host.source_reads, 1);
    assert_eq!(host.admission_observations, 4);
    Ok(())
}

fn dependency_fixture() -> Result<
    (
        super::super::ingestion_support::TestHost,
        neural_stream_memory_ir_core::summary_zoom::Request,
    ),
    &'static str,
> {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let mut third = super::super::support::record("source-c", 1)?;
    third.content_identity = identity(b"gamma");
    third.valid_time.from = Some(5);
    third.valid_time.until = Some(200);
    third.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Public;
    host.source_records.push(third);
    host.source_bytes.push(b"gamma".to_vec());
    request.query.bounds.page_items = 3;
    request.query.bounds.total_items = 3;
    request.query_policy.max_page_items = 3;
    request.query_policy.max_total_items = 3;
    request.query_policy.max_scan_items = 3;
    super::select_image_candidates(&host, &mut request)?;

    let artifact_a = host.source_records[0].artifact_id.clone();
    let artifact_b = host.source_records[1].artifact_id.clone();
    request.image_policy.max_candidates = 3;
    request.image_policy.max_dependencies = 3;
    request.image_policy.minimum_relevance_ppm = 0;
    for candidate in &mut request.image.candidates {
        candidate.dependencies.clear();
        candidate.context_tokens = 1;
        match candidate.artifact_id.as_str() {
            "source-a" | "source-c" => candidate.relevance_ppm = 1_000_000,
            "source-b" => {
                candidate.relevance_ppm = 1_000_000;
                candidate.dependencies.push(artifact_a.clone());
            }
            _ => return Err("dependency fixture source identity"),
        }
    }
    let index_a = host
        .source_records
        .iter()
        .position(|record| record.artifact_id == artifact_a)
        .ok_or("dependency source record")?;
    let index_b = host
        .source_records
        .iter()
        .position(|record| record.artifact_id == artifact_b)
        .ok_or("dependent source record")?;
    host.source_records[index_a].valid_time.from = Some(10);
    host.source_records[index_b].valid_time.from = Some(20);
    request.image.candidates.iter_mut().for_each(|candidate| {
        if candidate.artifact_id == artifact_a {
            candidate.valid_time = host.source_records[index_a].valid_time;
        } else if candidate.artifact_id == artifact_b {
            candidate.valid_time = host.source_records[index_b].valid_time;
        }
    });
    host.source_bytes[index_a] = b"broken alpha".to_vec();
    request.image.budget.artifact_items = 3;
    request.image.budget.context_tokens = 1_000;
    request.image.budget.belief_items = 3;
    request.image.budget.experience_items = 3;
    request.image.budget.progress_items = 3;
    let image = neural_stream_memory_ir_image_core::image::plan(
        request.image.clone(),
        request.image_policy,
    )
    .map_err(|_| "dependency image plan")?;
    assert!(
        image
            .selected
            .iter()
            .any(|selected| selected.artifact_id == artifact_b)
    );
    Ok((host, request))
}

// Descendants cannot be read when their selected dependency lacks an admitted leaf.
#[test]
fn dependent_source_requires_the_matching_admitted_leaf() -> super::super::support::TestResult {
    let (mut host, request) = dependency_fixture()?;
    let mut limit = super::bounds();
    limit.depth_count = 4;
    limit.fanout_count = 4;
    limit.leaf_count = 3;
    limit.context_tokens = 1_000;
    limit.total_work_count = 20;
    let prepared = neural_stream_memory_ir_core::summary_zoom::prepare(request.clone())
        .map_err(|_| "dependency query and image preparation")?;
    let query_plan = prepared.query_plan().clone();
    let page =
        neural_stream_memory_ir_query_core::query::scan(&query_plan, host.source_records.clone())
            .map_err(|_| "dependency query page")?;
    let base = neural_stream_memory_ir_core::summary_zoom::complete(prepared, page)
        .map_err(|_| "dependency projection")?;
    let dependent_index = base
        .query_records
        .iter()
        .position(|record| record.artifact_id.as_str() == "source-b")
        .ok_or("dependent query record")?;
    let preflight = neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, limit)
        .map_err(|_| "dependency source preflight")?;
    let dependent_index =
        u32::try_from(dependent_index).map_err(|_| "dependent query record index")?;
    assert!(preflight.selected_indices().contains(&dependent_index));
    let preflight_order: Vec<_> = preflight
        .selected_indices()
        .iter()
        .map(|index| base.query_records[*index as usize].artifact_id.as_str())
        .collect();
    assert_eq!(preflight_order, ["source-c", "source-a", "source-b"]);
    let dependent_dependencies = base
        .selected_dependencies
        .iter()
        .find(|(artifact, _)| artifact.as_str() == "source-b")
        .map(|(_, dependencies)| dependencies.as_slice())
        .ok_or("dependent image edge")?;
    assert_eq!(
        dependent_dependencies,
        &[host.source_records[0].artifact_id.clone()]
    );
    let response =
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit)
            .map_err(|_| "unavailable dependency remains excluded")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 2);
    assert_eq!(host.admission_observations, 6);
    let audit = super::take_audit()?;
    let covered_sources: Vec<_> = audit
        .nodes
        .iter()
        .filter_map(|node| node.leaf.as_ref().map(|leaf| leaf.source))
        .collect();
    assert_eq!(covered_sources, [identity(b"gamma")]);
    assert!(audit.exclusions.iter().any(|exclusion| {
        exclusion.artifact.as_str() == "source-a"
            && exclusion.reason
                == neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Unavailable
    }));
    assert!(audit.exclusions.iter().any(|exclusion| {
        exclusion.artifact.as_str() == "source-b"
            && exclusion.reason
                == neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Truncated
    }));
    Ok(())
}
