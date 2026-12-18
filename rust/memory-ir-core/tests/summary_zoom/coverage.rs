type TestResult = Result<(), &'static str>;

mod binding;
mod visibility;

fn base() -> Result<neural_stream_memory_ir_core::summary_zoom::Plan, &'static str> {
    let mut request = super::support::request()?;
    request.image.candidates[1].conflict =
        neural_stream_memory_ir_image_core::image::ConflictState::None;
    let prepared =
        neural_stream_memory_ir_core::summary_zoom::prepare(request).map_err(|_| "prepare")?;
    neural_stream_memory_ir_core::summary_zoom::complete(prepared, super::page()?)
        .map_err(|_| "complete")
}

const fn raw_leaf(
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> neural_stream_memory_ir_core::summary_zoom::RawLeaf {
    let child = record.content_identity.digest_bytes()[0].saturating_add(40);
    neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(child),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes: 5,
        chronology: 10,
    }
}

fn inputs(
    base: &neural_stream_memory_ir_core::summary_zoom::Plan,
) -> Vec<neural_stream_memory_ir_core::summary_zoom::coverage::Input> {
    let mut inputs = Vec::with_capacity(base.query_records.len());
    for record in &base.query_records {
        inputs.push(
            neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                artifact: record.artifact_id.clone(),
                leaf: Some(raw_leaf(record)),
            },
        );
    }
    inputs
}

const fn bounds() -> neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
    neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
        depth_count: 2,
        fanout_count: 2,
        leaf_count: 2,
        context_tokens: 50,
        total_work_count: 8,
    }
}

#[test]
fn equal_time_uses_content_identity_and_accounts_for_bound() -> TestResult {
    let base = base()?;
    let mut limit = bounds();
    limit.leaf_count = 1;
    let first =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit)
            .map_err(|_| "plan")?;
    let second =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit)
            .map_err(|_| "replay")?;
    assert_eq!(first, second);
    assert_eq!(first.nodes.len(), 1);
    assert_eq!(
        first.nodes[0].leaf.as_ref().ok_or("leaf")?.source,
        super::support::id(11)
    );
    assert_eq!(first.exclusions.len(), 1);
    assert_eq!(
        first.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Truncated
    );
    assert!(first.truncated);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&first),
        neural_stream_memory_ir_core::summary_zoom::coverage::Visibility::Unavailable
    );
    Ok(())
}

#[test]
fn exact_tree_descendants_and_omitted_child_rejected() -> TestResult {
    let base = base()?;
    let tree =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), bounds())
            .map_err(|_| "tree")?;
    assert_eq!(tree.nodes.len(), 3);
    assert_eq!(tree.roots, vec![2]);
    assert_eq!(tree.nodes[2].children, vec![0, 1]);
    assert_eq!((tree.nodes[2].from, tree.nodes[2].until), (10, 10));
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&tree),
        neural_stream_memory_ir_core::summary_zoom::coverage::Visibility::Available
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_nodes(
            &tree.nodes,
            &tree.roots
        ),
        Ok(())
    );
    let mut full_manifest = inputs(&base);
    full_manifest.push(
        neural_stream_memory_ir_core::summary_zoom::coverage::Input {
            artifact: super::support::record("interior", 14)?.artifact_id,
            leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: super::support::id(53),
                source: super::support::id(11),
                start_bytes: 1,
                end_bytes: 4,
                chronology: 10,
            }),
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_manifest(
            &tree.nodes,
            &tree.roots,
            &full_manifest,
            &[],
            true
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_manifest(
            &tree.nodes,
            &tree.roots,
            &inputs(&base),
            &[],
            false
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    let mut omitted = tree.nodes.clone();
    omitted[2].children.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_nodes(&omitted, &tree.roots),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    Ok(())
}

#[test]
fn invented_child_index_rejected() {
    let invented = vec![neural_stream_memory_ir_core::summary_zoom::coverage::Node {
        children: vec![0, 4],
        leaf: None,
        from: 10,
        until: 10,
    }];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_nodes(&invented, &[0]),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
}

#[test]
fn token_work_and_dependency_limits_never_invent_members() -> TestResult {
    let base = base()?;
    let mut limit = bounds();
    limit.context_tokens = 25;
    let token_limited =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit)
            .map_err(|_| "token")?;
    assert_eq!(token_limited.nodes.len(), 1);
    assert_eq!(
        token_limited.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Truncated
    );
    limit = bounds();
    limit.total_work_count = 3;
    let work_limited =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit)
            .map_err(|_| "work")?;
    assert_eq!(work_limited.nodes.len(), 1);
    assert_eq!(work_limited.work_count, 3);
    assert!(work_limited.truncated);
    limit.total_work_count = 1;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Bounds)
    );
    let mut dependent = base.clone();
    let dependency = dependent.selected_dependencies[1].0.clone();
    dependent.selected_dependencies[0].1.push(dependency);
    let dependency_limited = neural_stream_memory_ir_core::summary_zoom::coverage::plan(
        &dependent,
        &inputs(&dependent),
        bounds(),
    )
    .map_err(|_| "dependency")?;
    assert!(dependency_limited.truncated);
    assert_eq!(
        dependency_limited.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Truncated
    );
    Ok(())
}

// Group nodes consume budget after source reads; equality leaves no work for grouping.
#[test]
fn grouping_cannot_exceed_the_exact_remaining_work_budget() -> TestResult {
    let base = base()?;
    let mut limit = bounds();
    // Two page records plus two source inspections exhaust this budget.
    limit.total_work_count = 4;
    let plan =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), limit)
            .map_err(|_| "plan")?;
    assert_eq!(plan.nodes.len(), 2);
    assert_eq!(plan.roots, vec![0, 1]);
    assert_eq!(plan.work_count, 4);
    assert!(plan.truncated);
    Ok(())
}

// An incomplete final fanout chunk remains a leaf root, never a one-child group.
#[test]
fn grouping_leaves_a_singleton_chunk_ungrouped() -> TestResult {
    let mut base = base()?;
    let template = base.image.selected[0].clone();
    let records = vec![
        super::support::record("singleton-a", 11)?,
        super::support::record("singleton-b", 12)?,
        super::support::record("singleton-c", 13)?,
    ];
    base.query_records = records.clone();
    base.image.selected.clear();
    base.selected_dependencies.clear();
    base.query_exclusions.clear();
    for record in &records {
        let mut selected = template.clone();
        selected.artifact_id = record.artifact_id.clone();
        selected.content_identity = record.content_identity;
        base.image.selected.push(selected);
        base.selected_dependencies
            .push((record.artifact_id.clone(), Vec::new()));
    }
    for (index, record) in base.query_records.iter_mut().enumerate() {
        record.valid_time.from = Some(100 + i64::try_from(index).map_err(|_| "index")?);
    }
    let supplied: Vec<_> = base
        .query_records
        .iter()
        .map(|record| {
            let mut leaf = raw_leaf(record);
            leaf.chronology = record.valid_time.from.unwrap_or_default();
            neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                artifact: record.artifact_id.clone(),
                leaf: Some(leaf),
            }
        })
        .collect();
    let mut limit = bounds();
    limit.leaf_count = 3;
    limit.depth_count = 1;
    limit.context_tokens = 200;
    limit.total_work_count = 20;
    let plan = neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &supplied, limit)
        .map_err(|_| "plan")?;
    assert_eq!(plan.nodes.len(), 4);
    assert_eq!(plan.roots.len(), 2);
    assert!(plan.nodes[plan.roots[1] as usize].leaf.is_some());
    assert!(!plan.truncated);
    // Work is charged per page record, per source read and per group node: three
    // records, three leaf reads and the one group.
    assert_eq!(supplied.len(), 3);
    assert_eq!(plan.work_count, 3 + 3 + 1);
    Ok(())
}

// Declared fanout 64 is valid, and scan-only work exactly pays for every page record.
#[test]
fn preflight_accepts_exact_fanout_and_exact_scan_work() -> TestResult {
    let base = base()?;
    let mut limit = bounds();
    limit.fanout_count = 64;
    let prepared = neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, limit)
        .map_err(|_| "fanout 64")?;
    assert!(!prepared.selected_indices().is_empty());

    limit.fanout_count = 2;
    limit.total_work_count = u32::try_from(base.query_records.len()).map_err(|_| "record count")?;
    let prepared = neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, limit)
        .map_err(|_| "work equal to input count")?;
    assert!(prepared.selected_indices().is_empty());

    // Sixteen levels is the deepest admitted hierarchy; seventeen is refused.
    let mut deepest = bounds();
    deepest.depth_count = 16;
    neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, deepest)
        .map_err(|_| "depth 16")?;
    deepest.depth_count = 17;
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, deepest),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Bounds)
    ));
    Ok(())
}

// Zero work is invalid even when there are no page records to scan.
#[test]
fn zero_work_is_invalid_even_for_an_empty_page() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::Error;

    let mut base = base()?;
    base.query_records.clear();
    base.selected_dependencies.clear();
    let mut limit = bounds();
    limit.total_work_count = 0;
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, limit),
        Err(Error::Bounds)
    ));
    Ok(())
}

// A dependency on a later record cannot be admitted before that record is covered.
#[test]
fn dependency_order_is_closed_before_source_reads() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::prepare;

    let mut base = base()?;
    let first = base
        .query_records
        .iter()
        .min_by_key(|record| record.content_identity)
        .ok_or("first query record")?
        .artifact_id
        .clone();
    let last = base
        .query_records
        .iter()
        .max_by_key(|record| record.content_identity)
        .ok_or("last query record")?
        .artifact_id
        .clone();
    base.selected_dependencies
        .iter_mut()
        .find(|(artifact, _)| artifact == &first)
        .ok_or("first dependency row")?
        .1 = vec![last.clone()];

    let prepared = prepare(&base, bounds()).map_err(|_| "prepare")?;
    let last_index = base
        .query_records
        .iter()
        .position(|record| record.artifact_id == last)
        .ok_or("last record position")?;
    assert_eq!(
        prepared.selected_indices(),
        &[u32::try_from(last_index).map_err(|_| "index")?]
    );
    Ok(())
}

// An unavailable prerequisite span keeps its dependent out of the coverage plan.
#[test]
fn unavailable_dependency_leaf_blocks_its_dependent() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{plan, Reason};

    let mut base = base()?;
    let first = base
        .query_records
        .iter()
        .min_by_key(|record| record.content_identity)
        .ok_or("first query record")?
        .artifact_id
        .clone();
    let last = base
        .query_records
        .iter()
        .max_by_key(|record| record.content_identity)
        .ok_or("last query record")?
        .artifact_id
        .clone();
    base.selected_dependencies
        .iter_mut()
        .find(|(artifact, _)| artifact == &last)
        .ok_or("dependent row")?
        .1 = vec![first.clone()];
    let mut supplied = inputs(&base);
    let first_index = base
        .query_records
        .iter()
        .position(|record| record.artifact_id == first)
        .ok_or("first input index")?;
    supplied[first_index].leaf = None;
    let result = plan(&base, &supplied, bounds()).map_err(|_| "plan")?;
    assert!(result.nodes.is_empty());
    assert_eq!(result.exclusions.len(), 2);
    assert_eq!(result.exclusions[0].reason, Reason::Unavailable);
    assert_eq!(result.exclusions[1].artifact, last);
    assert_eq!(result.exclusions[1].reason, Reason::Truncated);
    assert!(result.truncated);
    Ok(())
}

// Source-read indices follow chronology and stable identities, not page storage order.
#[test]
fn preflight_sorts_selected_reads_independently_of_page_order() -> TestResult {
    let mut base = base()?;
    base.query_records.sort_by(|left, right| {
        (
            right.valid_time.from,
            right.content_identity,
            &right.artifact_id,
        )
            .cmp(&(
                left.valid_time.from,
                left.content_identity,
                &left.artifact_id,
            ))
    });
    assert_eq!(base.image.selected.len(), 2);

    let prepared = neural_stream_memory_ir_core::summary_zoom::coverage::prepare(&base, bounds())
        .map_err(|_| "preflight")?;
    assert_eq!(prepared.selected_indices(), &[1, 0]);
    Ok(())
}

// Each artifact has one image selection and one dependency row, and a query
// exclusion names, once, an artifact the page did not return. A repeated key,
// adjacent or not and with the same or different facts, is refused rather
// than letting whichever row comes first decide the read set or accounting
// for one source twice.
#[test]
fn repeated_selection_dependency_or_exclusion_rows_are_refused() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{prepare, Error};
    use neural_stream_memory_ir_query_core::query::{Exclusion, ExclusionReason};

    let base = base()?;
    let read_set = |plan: &neural_stream_memory_ir_core::summary_zoom::Plan| {
        prepare(plan, bounds()).map(|prepared| prepared.selected_indices().to_vec())
    };
    assert_eq!(read_set(&base), Ok(vec![0, 1]));

    let selected = base
        .image
        .selected
        .iter()
        .find(|item| item.artifact_id.as_str() == "source-a")
        .cloned()
        .ok_or("source-a selection")?;
    let mut costly = selected.clone();
    costly.context_tokens = 1_000;
    let end = base.image.selected.len();
    for (position, item) in [(end, costly.clone()), (0, costly), (end, selected)] {
        let mut repeated = base.clone();
        repeated.image.selected.insert(position, item);
        assert_eq!(read_set(&repeated), Err(Error::Input));
    }

    let row = base
        .selected_dependencies
        .iter()
        .find(|(artifact, _)| artifact.as_str() == "source-a")
        .cloned()
        .ok_or("source-a dependency row")?;
    let mut dependent = row.clone();
    dependent.1 = vec![super::support::record("source-b", 12)?.artifact_id];
    let end = base.selected_dependencies.len();
    for (position, item) in [(end, dependent.clone()), (0, dependent), (end, row)] {
        let mut repeated = base.clone();
        repeated.selected_dependencies.insert(position, item);
        assert_eq!(read_set(&repeated), Err(Error::Dependency));
    }

    let excluded = |name: &str, reason| -> super::support::Fixture<Exclusion> {
        Ok(Exclusion {
            artifact_id: super::support::record(name, 55)?.artifact_id,
            reason,
        })
    };
    let hidden = excluded("hidden", ExclusionReason::Sensitivity)?;
    let other = excluded("other-hidden", ExclusionReason::Scope)?;
    let mut accounted = base.clone();
    accounted.query_exclusions = vec![hidden.clone(), other.clone()];
    assert_eq!(read_set(&accounted), Ok(vec![0, 1]));
    for exclusions in [
        vec![hidden.clone(), hidden.clone()],
        vec![hidden.clone(), other.clone(), hidden.clone()],
        vec![hidden, excluded("hidden", ExclusionReason::Scope)?],
        // Exclusions naming either returned record.
        vec![excluded("source-a", ExclusionReason::Sensitivity)?],
        vec![other, excluded("source-b", ExclusionReason::Status)?],
    ] {
        let mut repeated = base.clone();
        repeated.query_exclusions = exclusions;
        assert_eq!(read_set(&repeated), Err(Error::Input));
    }
    Ok(())
}

// Manifest and node storage order do not affect exact covered-member equality.
#[test]
fn manifest_comparison_is_independent_of_manifest_and_node_order() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{validate_manifest, Input, Node};
    use neural_stream_memory_ir_core::summary_zoom::RawLeaf;

    let low_record = super::support::record("low-leaf", 11)?;
    let high_record = super::support::record("high-leaf", 12)?;
    let low_leaf = RawLeaf {
        child: super::support::id(31),
        source: low_record.content_identity,
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    };
    let high_leaf = RawLeaf {
        child: super::support::id(32),
        source: high_record.content_identity,
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    };
    let nodes = vec![
        Node {
            children: Vec::new(),
            leaf: Some(high_leaf.clone()),
            from: 10,
            until: 10,
        },
        Node {
            children: Vec::new(),
            leaf: Some(low_leaf.clone()),
            from: 10,
            until: 10,
        },
    ];
    let manifest = vec![
        Input {
            artifact: high_record.artifact_id,
            leaf: Some(high_leaf),
        },
        Input {
            artifact: low_record.artifact_id,
            leaf: Some(low_leaf),
        },
    ];
    assert_eq!(
        validate_manifest(&nodes, &[1, 0], &manifest, &[], true),
        Ok(())
    );
    Ok(())
}

// Covered leaves match the manifest on their exact byte span as well as on
// chronology, source and child identity.
#[test]
fn manifest_comparison_binds_exact_byte_spans() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Input, Node,
    };
    use neural_stream_memory_ir_core::summary_zoom::RawLeaf;

    let artifact = super::support::record("member-a", 11)?.artifact_id;
    let covered = RawLeaf {
        child: super::support::id(51),
        source: super::support::id(11),
        start_bytes: 0,
        end_bytes: 5,
        chronology: 10,
    };
    let nodes = [Node {
        children: Vec::new(),
        leaf: Some(covered.clone()),
        from: 10,
        until: 10,
    }];
    let decide = |start_bytes: u64, end_bytes: u64| {
        let manifest = [Input {
            artifact: artifact.clone(),
            leaf: Some(RawLeaf {
                start_bytes,
                end_bytes,
                ..covered.clone()
            }),
        }];
        validate_manifest(&nodes, &[0], &manifest, &[], true)
    };
    assert_eq!(decide(0, 5), Ok(()));
    for (start_bytes, end_bytes) in [(1, 5), (0, 4), (1, 4), (0, 6)] {
        assert_eq!(decide(start_bytes, end_bytes), Err(Error::Coverage));
    }
    Ok(())
}

#[test]
fn partial_scan_cannot_certify_a_group_or_drop_known_page_members() -> TestResult {
    let mut base = base()?;
    base.query_complete = false;
    base.query_truncated = true;
    let missing: Vec<_> = base
        .query_records
        .iter()
        .map(
            |record| neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                artifact: record.artifact_id.clone(),
                leaf: None,
            },
        )
        .collect();
    let partial =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &missing, bounds())
            .map_err(|_| "partial audit")?;
    assert_eq!(partial.exclusions.len(), base.query_records.len());
    assert!(partial.query_truncated);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&partial),
        neural_stream_memory_ir_core::summary_zoom::coverage::Visibility::Unavailable
    );
    assert!(partial.nodes.is_empty());
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs(&base), bounds()),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    Ok(())
}

#[test]
fn excluded_equal_time_member_prevents_false_interval_group() -> TestResult {
    let mut request = super::support::request()?;
    let extra = super::support::record("source-c", 13)?;
    let mut extra_candidate = request.image.candidates[0].clone();
    extra_candidate.artifact_id = extra.artifact_id.clone();
    extra_candidate.content_identity = extra.content_identity;
    extra_candidate.conflict = neural_stream_memory_ir_image_core::image::ConflictState::None;
    request.image.candidates.push(extra_candidate);
    request.query.bounds.page_items = 3;
    request.query.bounds.total_items = 3;
    request.query_policy.max_page_items = 3;
    request.query_policy.max_total_items = 3;
    request.query_policy.max_scan_items = 3;
    request.image_policy.max_candidates = 3;
    request.image.budget.artifact_items = 3;
    request.image.budget.context_tokens = 75;
    request.image.budget.experience_items = 3;
    let query = neural_stream_memory_ir_query_core::query::plan(
        request.query.clone(),
        request.query_policy,
    )
    .map_err(|_| "query plan")?;
    let mut records = super::support::records()?;
    records.push(extra);
    let page =
        neural_stream_memory_ir_query_core::query::scan(&query, records).map_err(|_| "page")?;
    let base = neural_stream_memory_ir_core::summary_zoom::complete(
        neural_stream_memory_ir_core::summary_zoom::prepare(request).map_err(|_| "prepare")?,
        page,
    )
    .map_err(|_| "complete")?;
    let inputs: Vec<_> = base
        .query_records
        .iter()
        .map(
            |record| neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                artifact: record.artifact_id.clone(),
                leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        [record.content_identity.digest_bytes()[0].saturating_add(40); 32],
                    ),
                    source: record.content_identity,
                    start_bytes: 0,
                    end_bytes: 5,
                    chronology: 10,
                }),
            },
        )
        .collect();
    let mut limit = bounds();
    limit.leaf_count = 3;
    let plan = neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs, limit)
        .map_err(|_| "excluded interval")?;
    assert_eq!(plan.nodes.len(), 2);
    assert_eq!(plan.roots, vec![0, 1]);
    assert_eq!(plan.exclusions.len(), 1);
    assert_eq!(
        plan.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Image
    );
    Ok(())
}

// Exclusions before or after a group interval do not suppress valid grouping.
#[test]
fn exclusions_outside_group_endpoints_do_not_block_grouping() -> TestResult {
    for excluded_at in [5, 30] {
        let mut request = super::support::request()?;
        let extra = super::support::record("source-c", 13)?;
        let mut extra_candidate = request.image.candidates[0].clone();
        extra_candidate.artifact_id = extra.artifact_id.clone();
        extra_candidate.content_identity = extra.content_identity;
        extra_candidate.valid_time.from = Some(20);
        extra_candidate.conflict = neural_stream_memory_ir_image_core::image::ConflictState::None;
        request.image.candidates.push(extra_candidate);
        for candidate in &mut request.image.candidates {
            candidate.valid_time.from = Some(match candidate.artifact_id.as_str() {
                "source-a" => 10,
                _ => excluded_at,
            });
        }
        request.image.candidates[2].valid_time.from = Some(20);
        request.query.bounds.page_items = 3;
        request.query.bounds.total_items = 3;
        request.query_policy.max_page_items = 3;
        request.query_policy.max_total_items = 3;
        request.query_policy.max_scan_items = 3;
        request.image_policy.max_candidates = 3;
        request.image.budget.artifact_items = 3;
        request.image.budget.context_tokens = 75;
        request.image.budget.experience_items = 3;

        let query = neural_stream_memory_ir_query_core::query::plan(
            request.query.clone(),
            request.query_policy,
        )
        .map_err(|_| "query plan")?;
        let mut records = super::support::records()?;
        for record in &mut records {
            record.valid_time.from = Some(if record.artifact_id.as_str() == "source-a" {
                10
            } else {
                excluded_at
            });
        }
        let mut excluded = extra;
        excluded.valid_time.from = Some(20);
        records.push(excluded);
        let page =
            neural_stream_memory_ir_query_core::query::scan(&query, records).map_err(|_| "page")?;
        let base = neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(request).map_err(|_| "prepare")?,
            page,
        )
        .map_err(|_| "complete")?;
        let inputs: Vec<_> = base
            .query_records
            .iter()
            .map(|record| {
                let mut leaf = raw_leaf(record);
                leaf.chronology = record.valid_time.from.unwrap_or_default();
                neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                    artifact: record.artifact_id.clone(),
                    leaf: Some(leaf),
                }
            })
            .collect();
        let mut limits = bounds();
        limits.leaf_count = 3;
        let plan =
            neural_stream_memory_ir_core::summary_zoom::coverage::plan(&base, &inputs, limits)
                .map_err(|_| "coverage plan")?;
        assert_eq!(plan.nodes.len(), 3);
        assert_eq!(plan.roots, vec![2]);
        assert_eq!(plan.exclusions.len(), 1);
        assert_eq!(plan.exclusions[0].chronology, Some(excluded_at));
    }
    Ok(())
}

// A summary group certifies only the members it was built from. The producer
// never groups over an excluded member, and binding a candidate refuses such an
// interval; validating a supplied plan must refuse it too.
#[test]
fn grouped_interval_may_not_span_an_excluded_page_member() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        plan as plan_coverage, validate_manifest, Error, Exclusion, Input, Reason,
    };

    let base = base()?;
    let tree = plan_coverage(&base, &inputs(&base), bounds()).map_err(|_| "tree")?;
    let interior = super::support::record("interior", 14)?;
    let mut manifest = inputs(&base);
    manifest.push(Input {
        artifact: interior.artifact_id.clone(),
        leaf: None,
    });

    let inside = Exclusion {
        artifact: interior.artifact_id.clone(),
        reason: Reason::Unavailable,
        chronology: Some(10),
    };
    assert_eq!(
        validate_manifest(
            &tree.nodes,
            &tree.roots,
            &manifest,
            core::slice::from_ref(&inside),
            true
        ),
        Err(Error::Coverage)
    );

    let outside = Exclusion {
        chronology: Some(99),
        ..inside
    };
    assert_eq!(
        validate_manifest(&tree.nodes, &tree.roots, &manifest, &[outside], true),
        Ok(())
    );
    let before = Exclusion {
        artifact: interior.artifact_id,
        reason: Reason::Unavailable,
        chronology: Some(9),
    };
    assert_eq!(
        validate_manifest(&tree.nodes, &tree.roots, &manifest, &[before], true),
        Ok(())
    );
    Ok(())
}

// An excluded member that carries a verified leaf lies at that leaf's own
// chronology, which is where the producer records its exclusion. An exclusion
// without that time, or at another time, cannot take the member out of a group
// interval that spans it.
#[test]
fn excluded_member_keeps_its_manifest_leaf_chronology() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Exclusion, Input, Node, Reason,
    };
    use neural_stream_memory_ir_core::summary_zoom::RawLeaf;

    let leaf = |child: u8, source: u8, chronology: i64| RawLeaf {
        child: super::support::id(child),
        source: super::support::id(source),
        start_bytes: 0,
        end_bytes: 5,
        chronology,
    };
    let node = |raw: &RawLeaf| Node {
        children: Vec::new(),
        leaf: Some(raw.clone()),
        from: raw.chronology,
        until: raw.chronology,
    };
    let first = leaf(51, 11, 10);
    let last = leaf(52, 12, 20);
    let manifest = vec![
        Input {
            artifact: super::support::record("member-a", 11)?.artifact_id,
            leaf: Some(first.clone()),
        },
        Input {
            artifact: super::support::record("member-b", 12)?.artifact_id,
            leaf: Some(last.clone()),
        },
        Input {
            artifact: super::support::record("member-c", 13)?.artifact_id,
            leaf: Some(leaf(53, 13, 15)),
        },
    ];
    let excluded = |chronology: Option<i64>| {
        [Exclusion {
            artifact: manifest[2].artifact.clone(),
            reason: Reason::Truncated,
            chronology,
        }]
    };
    let ungrouped = vec![node(&first), node(&last)];
    let mut grouped = ungrouped.clone();
    grouped.push(Node {
        children: vec![0, 1],
        leaf: None,
        from: 10,
        until: 20,
    });

    // At its own chronology the member is accounted for, and a group over it fails.
    assert_eq!(
        validate_manifest(&ungrouped, &[0, 1], &manifest, &excluded(Some(15)), true),
        Ok(())
    );
    assert_eq!(
        validate_manifest(&grouped, &[2], &manifest, &excluded(Some(15)), true),
        Err(Error::Coverage)
    );
    for chronology in [None, Some(14), Some(16), Some(99)] {
        assert_eq!(
            validate_manifest(&ungrouped, &[0, 1], &manifest, &excluded(chronology), true),
            Err(Error::Coverage)
        );
    }
    // The same misplaced exclusions would otherwise certify the spanning group.
    for chronology in [None, Some(99)] {
        assert_eq!(
            validate_manifest(&grouped, &[2], &manifest, &excluded(chronology), true),
            Err(Error::Coverage)
        );
    }
    Ok(())
}

// Each structural rule rejects a malformed node tree: a leaf whose interval is
// not its own chronology, an interior range that does not start at its first
// child, descending roots, a duplicate child, and an unreferenced node.
#[test]
fn malformed_node_trees_are_refused_one_rule_at_a_time() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{validate_nodes, Error, Node};

    let leaf = |chronology: i64, source: u8| Node {
        children: Vec::new(),
        leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: super::support::id(source),
            source: super::support::id(source),
            start_bytes: 0,
            end_bytes: 4,
            chronology,
        }),
        from: chronology,
        until: chronology,
    };
    let interior = |children: Vec<u32>, from: i64, until: i64| Node {
        children,
        leaf: None,
        from,
        until,
    };

    let mut stretched = leaf(10, 50);
    stretched.until = 11;
    assert_eq!(validate_nodes(&[stretched], &[0]), Err(Error::Coverage));

    assert_eq!(
        validate_nodes(
            &[leaf(10, 50), leaf(20, 51), interior(vec![0, 1], 11, 20)],
            &[2]
        ),
        Err(Error::Coverage)
    );

    assert_eq!(
        validate_nodes(
            &[
                leaf(10, 50),
                leaf(20, 51),
                interior(vec![0, 1], 10, 20),
                leaf(15, 52),
            ],
            &[2, 3]
        ),
        Err(Error::Coverage)
    );

    assert_eq!(
        validate_nodes(&[leaf(10, 50), leaf(5, 51)], &[0, 1]),
        Err(Error::Coverage)
    );

    assert_eq!(
        validate_nodes(&[leaf(10, 50), interior(vec![0, 0], 10, 10)], &[1]),
        Err(Error::Coverage)
    );

    assert_eq!(
        validate_nodes(
            &[
                leaf(10, 50),
                leaf(20, 51),
                interior(vec![0, 1], 10, 20),
                leaf(30, 52),
            ],
            &[2]
        ),
        Err(Error::Coverage)
    );

    let mut leaf_with_child = leaf(20, 51);
    leaf_with_child.children.push(0);
    assert_eq!(
        validate_nodes(&[leaf(10, 50), leaf_with_child], &[0, 1]),
        Err(Error::Coverage)
    );

    let mut wrong_leaf_from = leaf(10, 50);
    wrong_leaf_from.from = 11;
    assert_eq!(
        validate_nodes(&[wrong_leaf_from], &[0]),
        Err(Error::Coverage)
    );

    // Equal adjacent chronology and identity keys are accepted (strict ordering).
    assert_eq!(
        validate_nodes(
            &[leaf(10, 50), leaf(10, 50), interior(vec![0, 1], 10, 10)],
            &[2]
        ),
        Ok(())
    );

    // Descending source identity violates child order without an interval overlap.
    assert_eq!(
        validate_nodes(
            &[leaf(10, 52), leaf(10, 51), interior(vec![0, 1], 10, 10)],
            &[2]
        ),
        Err(Error::Coverage)
    );

    // Nested intervals cannot overlap a later child even if chronology keys ascend.
    assert_eq!(
        validate_nodes(
            &[
                leaf(10, 50),
                leaf(20, 51),
                interior(vec![0, 1], 10, 20),
                leaf(15, 52),
                interior(vec![2, 3], 10, 15),
            ],
            &[4]
        ),
        Err(Error::Coverage)
    );

    // A group's until endpoint must be its final descendant's exact endpoint.
    assert_eq!(
        validate_nodes(
            &[leaf(10, 50), leaf(20, 51), interior(vec![0, 1], 10, 21)],
            &[2]
        ),
        Err(Error::Coverage)
    );

    assert_eq!(
        validate_nodes(&[leaf(10, 52), leaf(10, 51)], &[0, 1]),
        Err(Error::Coverage)
    );
    // Equal root keys and adjoining endpoints are valid, not descending.
    assert_eq!(
        validate_nodes(&[leaf(10, 50), leaf(10, 50)], &[0, 1]),
        Ok(())
    );
    Ok(())
}

// A leaf names a present child and source over a non-empty byte span, in the
// node tree and in the manifest alike, as the planner requires of its inputs.
// An excluded member's leaf is never compared with a node, so it is checked too.
#[test]
fn leaves_with_absent_identities_or_empty_spans_are_refused() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, validate_nodes, Error, Exclusion, Input, Node, Reason,
    };
    use neural_stream_memory_ir_core::summary_zoom::RawLeaf;

    let artifact = super::support::record("member-a", 11)?.artifact_id;
    let decide = |leaf: &RawLeaf| {
        let nodes = [Node {
            children: Vec::new(),
            leaf: Some(leaf.clone()),
            from: leaf.chronology,
            until: leaf.chronology,
        }];
        let manifest = [Input {
            artifact: artifact.clone(),
            leaf: Some(leaf.clone()),
        }];
        let excluded = [Exclusion {
            artifact: artifact.clone(),
            reason: Reason::Unavailable,
            chronology: Some(leaf.chronology),
        }];
        (
            validate_nodes(&nodes, &[0]),
            validate_manifest(&nodes, &[0], &manifest, &[], true),
            validate_manifest(&[], &[], &manifest, &excluded, true),
        )
    };
    let valid = RawLeaf {
        child: super::support::id(51),
        source: super::support::id(11),
        start_bytes: 0,
        end_bytes: 5,
        chronology: 10,
    };
    assert_eq!(decide(&valid), (Ok(()), Ok(()), Ok(())));

    let mut absent_child = valid.clone();
    absent_child.child = super::support::id(0);
    let mut absent_source = valid.clone();
    absent_source.source = super::support::id(0);
    let mut empty_span = valid.clone();
    empty_span.start_bytes = 5;
    let mut reversed_span = valid;
    reversed_span.start_bytes = 6;
    for leaf in [absent_child, absent_source, empty_span, reversed_span] {
        assert_eq!(
            decide(&leaf),
            (
                Err(Error::Coverage),
                Err(Error::Coverage),
                Err(Error::Coverage)
            )
        );
    }
    Ok(())
}

// A self-referential interior node is never a valid child, even without roots.
#[test]
fn interior_nodes_must_only_reference_earlier_nodes() {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{validate_nodes, Error, Node};

    let leaf = Node {
        children: Vec::new(),
        leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: super::support::id(50),
            source: super::support::id(51),
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }),
        from: 10,
        until: 10,
    };
    let self_referential = Node {
        children: vec![0, 1],
        leaf: None,
        from: 10,
        until: 10,
    };
    assert_eq!(
        validate_nodes(&[leaf, self_referential], &[]),
        Err(Error::Coverage)
    );
}

// A manifest must pair each covered member exactly once and never repeat an
// exclusion for one artifact; the node set may not certify one child twice.
#[test]
fn manifest_membership_is_paired_exactly_once() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        plan as plan_coverage, validate_manifest, Error, Exclusion, Input, Reason,
    };

    let base = base()?;
    let tree = plan_coverage(&base, &inputs(&base), bounds()).map_err(|_| "tree")?;
    let manifest = inputs(&base);
    assert_eq!(
        validate_manifest(&tree.nodes, &tree.roots, &manifest, &[], true),
        Ok(())
    );

    let mut duplicated = tree.nodes.clone();
    duplicated[1].leaf = duplicated[0].leaf.clone();
    assert_eq!(
        validate_manifest(&duplicated, &tree.roots, &manifest, &[], true),
        Err(Error::Coverage)
    );

    let artifact = manifest[0].artifact.clone();
    let twice = [
        Exclusion {
            artifact: artifact.clone(),
            reason: Reason::Unavailable,
            chronology: Some(10),
        },
        Exclusion {
            artifact,
            reason: Reason::Query,
            chronology: Some(10),
        },
    ];
    assert_eq!(
        validate_manifest(&tree.nodes, &tree.roots, &manifest, &twice, true),
        Err(Error::Coverage)
    );

    let mut extra = manifest.clone();
    extra.push(Input {
        artifact: super::support::record("unbound-extra", 98)?.artifact_id,
        leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: super::support::id(97),
            source: super::support::id(98),
            start_bytes: 0,
            end_bytes: 4,
            chronology: 10,
        }),
    });
    assert_eq!(
        validate_manifest(&tree.nodes, &tree.roots, &extra, &[], true),
        Err(Error::Coverage)
    );

    // Distinct manifest members may not share a child identity, even when their
    // remaining leaf tuple fields make the manifest comparison appear exact.
    let shared = super::support::id(96);
    let duplicate_nodes = vec![
        neural_stream_memory_ir_core::summary_zoom::coverage::Node {
            children: Vec::new(),
            leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: shared,
                source: super::support::id(93),
                start_bytes: 0,
                end_bytes: 4,
                chronology: 10,
            }),
            from: 10,
            until: 10,
        },
        neural_stream_memory_ir_core::summary_zoom::coverage::Node {
            children: Vec::new(),
            leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: shared,
                source: super::support::id(94),
                start_bytes: 0,
                end_bytes: 4,
                chronology: 20,
            }),
            from: 20,
            until: 20,
        },
    ];
    let duplicate_manifest = vec![
        Input {
            artifact: super::support::record("shared-child-a", 93)?.artifact_id,
            leaf: duplicate_nodes[0].leaf.clone(),
        },
        Input {
            artifact: super::support::record("shared-child-b", 94)?.artifact_id,
            leaf: duplicate_nodes[1].leaf.clone(),
        },
    ];
    assert_eq!(
        validate_manifest(&duplicate_nodes, &[0, 1], &duplicate_manifest, &[], true),
        Err(Error::Coverage)
    );
    Ok(())
}

// A manifest names each page member once. A repeated member could pair one
// artifact with two covered leaves, or let one exclusion account for two
// entries, wherever the repeat appears.
#[test]
fn manifest_may_not_repeat_a_member() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Exclusion, Input, Node, Reason,
    };
    use neural_stream_memory_ir_core::summary_zoom::RawLeaf;

    let leaf = |child: u8, source: u8, chronology: i64| RawLeaf {
        child: super::support::id(child),
        source: super::support::id(source),
        start_bytes: 0,
        end_bytes: 5,
        chronology,
    };
    let first = leaf(51, 11, 10);
    let last = leaf(52, 12, 20);
    let nodes: Vec<_> = [&first, &last]
        .into_iter()
        .map(|raw| Node {
            children: Vec::new(),
            leaf: Some(raw.clone()),
            from: raw.chronology,
            until: raw.chronology,
        })
        .collect();
    let member = |name: &str, raw: Option<&RawLeaf>| -> super::support::Fixture<Input> {
        Ok(Input {
            artifact: super::support::record(name, 11)?.artifact_id,
            leaf: raw.cloned(),
        })
    };
    let hidden = [Exclusion {
        artifact: member("member-z", None)?.artifact,
        reason: Reason::Unavailable,
        chronology: None,
    }];

    let distinct = vec![
        member("member-z", None)?,
        member("member-a", Some(&first))?,
        member("member-b", Some(&last))?,
    ];
    assert_eq!(
        validate_manifest(&nodes, &[0, 1], &distinct, &hidden, true),
        Ok(())
    );
    // One artifact claimed by both covered leaves.
    let differing = vec![
        member("member-a", Some(&first))?,
        member("member-a", Some(&last))?,
    ];
    assert_eq!(
        validate_manifest(&nodes, &[0, 1], &differing, &[], true),
        Err(Error::Coverage)
    );
    // The same excluded member listed again, apart from its first entry.
    let mut identical = distinct;
    identical.push(member("member-z", None)?);
    assert_eq!(
        validate_manifest(&nodes, &[0, 1], &identical, &hidden, true),
        Err(Error::Coverage)
    );
    Ok(())
}

// A one-child group cannot claim hierarchy coverage; its interval could disguise a leaf.
#[test]
fn one_child_group_is_rejected() {
    let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(51),
        source: super::support::id(52),
        start_bytes: 0,
        end_bytes: 4,
        chronology: 10,
    };
    let nodes = [
        neural_stream_memory_ir_core::summary_zoom::coverage::Node {
            children: Vec::new(),
            leaf: Some(leaf),
            from: 10,
            until: 10,
        },
        neural_stream_memory_ir_core::summary_zoom::coverage::Node {
            children: vec![0],
            leaf: None,
            from: 10,
            until: 10,
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::validate_nodes(&nodes, &[1]),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
}

// A record without chronology cannot consume a source-read slot.
#[test]
fn missing_chronology_does_not_consume_the_source_read_slot() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{plan, Reason};

    let mut base = base()?;
    let missing_index = base
        .query_records
        .iter()
        .position(|record| record.artifact_id.as_str() == "source-b")
        .ok_or("missing source-b")?;
    base.query_records[missing_index].valid_time.from = None;
    let mut bounded = bounds();
    bounded.leaf_count = 1;
    let mut supplied = inputs(&base);
    supplied[missing_index].leaf = None;
    let result = plan(&base, &supplied, bounded).map_err(|_| "plan")?;
    assert_eq!(result.nodes.len(), 1);
    assert_eq!(
        result.nodes[0].leaf.as_ref().ok_or("selected leaf")?.source,
        super::support::id(11)
    );
    let missing = result
        .exclusions
        .iter()
        .find(|item| item.artifact.as_str() == "source-b")
        .ok_or("missing chronology exclusion")?;
    assert_eq!(missing.reason, Reason::Unavailable);
    assert_eq!(missing.chronology, None);
    Ok(())
}

// Declared planning bounds are validated before selection: fanout in 2..=64,
// depth at most 16, and no zero leaf, work or token budget.
#[test]
fn malformed_planning_bounds_are_refused() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        plan, plan as plan_coverage, Error,
    };

    let base = base()?;
    let inputs = inputs(&base);
    assert!(
        plan_coverage(&base, &inputs, bounds()).is_ok(),
        "the fixture bounds must plan"
    );
    let mut cases = Vec::new();
    let mut narrow = bounds();
    narrow.fanout_count = 1;
    cases.push(narrow);
    let mut wide = bounds();
    wide.fanout_count = 65;
    cases.push(wide);
    let mut deep = bounds();
    deep.depth_count = 17;
    cases.push(deep);
    let mut no_leaf = bounds();
    no_leaf.leaf_count = 0;
    cases.push(no_leaf);
    let mut no_work = bounds();
    no_work.total_work_count = 0;
    cases.push(no_work);
    let mut no_tokens = bounds();
    no_tokens.context_tokens = 0;
    cases.push(no_tokens);
    for case in cases {
        assert_eq!(plan(&base, &inputs, case), Err(Error::Bounds));
    }
    Ok(())
}

// The base read plan's epoch, principal, policy and authority identities are
// copied into the coverage plan, and its record content becomes each leaf's
// source: all must be present, and the epoch must be the query's, before any
// source is selected.
#[test]
fn base_plan_identities_and_epoch_are_refused_before_selection() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        plan as plan_coverage, prepare, Error,
    };

    let base = base()?;
    let accepted = plan_coverage(&base, &inputs(&base), bounds()).map_err(|_| "control")?;
    assert_eq!(
        (
            accepted.epoch,
            accepted.principal,
            accepted.policy,
            accepted.authority
        ),
        (
            super::support::epoch(2),
            super::support::id(3),
            super::support::id(40),
            super::support::id(4)
        )
    );

    let absent = super::support::id(0);
    let mut cases = Vec::new();
    // Both epochs absent, so only absence is wrong.
    let mut epoch = base.clone();
    epoch.epoch = super::support::epoch(0);
    epoch.query.epoch = super::support::epoch(0);
    cases.push(epoch);
    let mut split_epoch = base.clone();
    split_epoch.epoch = super::support::epoch(9);
    cases.push(split_epoch);
    let mut principal = base.clone();
    principal.query.principal_identity = absent;
    cases.push(principal);
    let mut policy = base.clone();
    policy.query.policy_identity = absent;
    cases.push(policy);
    let mut authority = base.clone();
    authority.query.authority_decision_identity = absent;
    cases.push(authority);
    // The record and its image selection agree on the absent content.
    let mut source = base.clone();
    for record in &mut source.query_records {
        if record.artifact_id.as_str() == "source-a" {
            record.content_identity = absent;
        }
    }
    for selected in &mut source.image.selected {
        if selected.artifact_id.as_str() == "source-a" {
            selected.content_identity = absent;
        }
    }
    cases.push(source);
    for case in cases {
        assert_eq!(
            prepare(&case, bounds()).map(|prepared| prepared.selected_indices().to_vec()),
            Err(Error::Input)
        );
        assert_eq!(
            plan_coverage(&case, &inputs(&case), bounds()),
            Err(Error::Input)
        );
    }
    Ok(())
}

// Inputs must match the page one-for-one, and each leaf must describe its
// record's source, chronology, non-empty span and non-absent child.
#[test]
fn malformed_inputs_are_refused_before_selection() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{plan as plan_coverage, Error};

    let base = base()?;
    let good = inputs(&base);
    assert!(plan_coverage(&base, &good, bounds()).is_ok());

    assert_eq!(plan_coverage(&base, &[], bounds()), Err(Error::Bounds));

    let mut wrong_artifact = good.clone();
    wrong_artifact[0].artifact = super::support::record("other-artifact", 60)?.artifact_id;
    assert_eq!(
        plan_coverage(&base, &wrong_artifact, bounds()),
        Err(Error::Input)
    );

    let mutate_leaf =
        |change: &dyn Fn(&mut neural_stream_memory_ir_core::summary_zoom::RawLeaf)| {
            let mut altered = good.clone();
            if let Some(leaf) = altered[0].leaf.as_mut() {
                change(leaf);
            }
            plan_coverage(&base, &altered, bounds())
        };
    assert_eq!(
        mutate_leaf(&|leaf| leaf.source = super::support::id(61)),
        Err(Error::Input)
    );
    assert_eq!(mutate_leaf(&|leaf| leaf.chronology = 11), Err(Error::Input));
    assert_eq!(mutate_leaf(&|leaf| leaf.start_bytes = 5), Err(Error::Input));
    assert_eq!(
        mutate_leaf(&|leaf| leaf.child = super::support::id(0)),
        Err(Error::Input)
    );
    Ok(())
}

// A page record is covered only under the image selection admitted for its
// exact content, and a page names each artifact once: otherwise content the
// image never admitted, or one artifact twice, would enter the read set.
#[test]
fn selection_content_and_record_artifacts_must_match_exactly() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{prepare, Error};

    let base = base()?;
    let mut roomy = bounds();
    roomy.leaf_count = 3;
    roomy.context_tokens = 75;
    roomy.total_work_count = 20;
    let read_set = |plan: &neural_stream_memory_ir_core::summary_zoom::Plan| {
        prepare(plan, roomy).map(|prepared| prepared.selected_indices().to_vec())
    };
    assert_eq!(read_set(&base), Ok(vec![0, 1]));

    let position = base
        .query_records
        .iter()
        .position(|record| record.artifact_id.as_str() == "source-a")
        .ok_or("source-a record")?;
    let mut changed = base.clone();
    changed.query_records[position].content_identity = super::support::id(13);
    assert_eq!(read_set(&changed), Err(Error::Input));

    // A repeat with other content sorts after source-b and an identical one next
    // to its first entry, whether or not the image selected the artifact.
    let mut later = base.query_records[position].clone();
    later.content_identity = super::support::id(13);
    let mut unselected = base.clone();
    unselected
        .image
        .selected
        .retain(|item| item.artifact_id.as_str() != "source-a");
    unselected
        .selected_dependencies
        .retain(|(artifact, _)| artifact.as_str() != "source-a");
    assert_eq!(read_set(&unselected), Ok(vec![1]));
    for plan in [&base, &unselected] {
        for record in [later.clone(), base.query_records[position].clone()] {
            let mut repeated = plan.clone();
            repeated.query_records.push(record);
            assert_eq!(read_set(&repeated), Err(Error::Input));
        }
    }
    Ok(())
}

// A manifest cannot certify a leaf node that is not reachable from a root.
#[test]
fn manifest_validation_rejects_unreferenced_nodes() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Input, Node,
    };

    let record = super::support::record("unrooted-leaf", 11)?;
    let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(70),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    };
    let nodes = [Node {
        children: Vec::new(),
        leaf: Some(leaf.clone()),
        from: 10,
        until: 10,
    }];
    let manifest = [Input {
        artifact: record.artifact_id,
        leaf: Some(leaf),
    }];
    assert_eq!(
        validate_manifest(&nodes, &[], &manifest, &[], true),
        Err(Error::Coverage)
    );
    Ok(())
}

// Duplicate exclusions for one member are a coverage error, not an early success.
#[test]
fn manifest_validation_rejects_duplicate_exclusions() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Exclusion, Input, Node, Reason,
    };

    let record = super::support::record("duplicate-exclusion", 11)?;
    let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(70),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    };
    let nodes = [Node {
        children: Vec::new(),
        leaf: Some(leaf.clone()),
        from: 10,
        until: 10,
    }];
    let manifest = [Input {
        artifact: record.artifact_id.clone(),
        leaf: Some(leaf),
    }];
    let exclusions = [
        Exclusion {
            artifact: record.artifact_id.clone(),
            reason: Reason::Unavailable,
            chronology: Some(10),
        },
        Exclusion {
            artifact: record.artifact_id,
            reason: Reason::Query,
            chronology: Some(10),
        },
    ];
    assert_eq!(
        validate_manifest(&nodes, &[0], &manifest, &exclusions, true),
        Err(Error::Coverage)
    );
    Ok(())
}

// A non-leaf page member must have exactly one explicit exclusion.
#[test]
fn manifest_validation_rejects_unaccounted_nonleaf_member() -> TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        validate_manifest, Error, Input, Node,
    };

    let record = super::support::record("unaccounted-member", 11)?;
    let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(70),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes: 1,
        chronology: 10,
    };
    let nodes = [Node {
        children: Vec::new(),
        leaf: Some(leaf),
        from: 10,
        until: 10,
    }];
    let manifest = [Input {
        artifact: record.artifact_id,
        leaf: None,
    }];
    assert_eq!(
        validate_manifest(&nodes, &[0], &manifest, &[], true),
        Err(Error::Coverage)
    );
    Ok(())
}
