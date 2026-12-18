#[test]
fn unknown_chronology_exclusion_or_tampered_group_refuses_candidate() -> super::TestResult {
    let base = super::base()?;
    let plan = neural_stream_memory_ir_core::summary_zoom::coverage::plan(
        &base,
        &super::inputs(&base),
        super::bounds(),
    )
    .map_err(|_| "tree")?;
    let leaves: Vec<_> = plan
        .nodes
        .iter()
        .filter_map(|node| node.leaf.clone())
        .collect();
    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: plan.epoch,
        content: super::super::support::id(70),
        manifest: super::super::support::id(71),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: 10,
        until: 10,
        compiler_version: super::super::support::id(72),
        compiler_config: super::super::support::id(73),
        policy: plan.policy,
        authority: plan.authority,
        tests: vec![super::super::support::id(74)],
        known_loss: "raw detail omitted".into(),
        uncertainty: "not verified truth".into(),
        generation: None,
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(&plan, 2, &candidate),
        Ok(())
    );
    let mut excluded_at_boundary = plan.clone();
    excluded_at_boundary.exclusions.push(
        neural_stream_memory_ir_core::summary_zoom::coverage::Exclusion {
            artifact: super::super::support::record("boundary-excluded", 98)?.artifact_id,
            reason: neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Unavailable,
            chronology: Some(10),
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
            &excluded_at_boundary,
            2,
            &candidate
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    // An excluded chronology outside either endpoint does not overlap the group.
    for chronology in [9, 11] {
        let mut outside = plan.clone();
        outside.exclusions.push(
            neural_stream_memory_ir_core::summary_zoom::coverage::Exclusion {
                artifact: super::super::support::record("outside-group", 97)?.artifact_id,
                reason: neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Unavailable,
                chronology: Some(chronology),
            },
        );
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
                &outside, 2, &candidate
            ),
            Ok(())
        );
    }
    let mut retained = candidate.clone();
    retained.epoch = super::super::support::epoch(1);
    retained.authority = super::super::support::id(75);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(&plan, 2, &retained),
        Ok(())
    );
    retained.policy = super::super::support::id(76);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(&plan, 2, &retained),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    let mut hidden = plan.clone();
    hidden.exclusions.push(
        neural_stream_memory_ir_core::summary_zoom::coverage::Exclusion {
            artifact: super::super::support::record("hidden-middle", 99)?.artifact_id,
            reason: neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Query,
            chronology: None,
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
            &hidden, 2, &candidate
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    let mut tampered = plan.clone();
    tampered.nodes[2].children.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
            &tampered, 2, &candidate
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::coverage::Error::Coverage)
    );
    Ok(())
}

// Binding refuses a truncated plan, a leaf index, a candidate range or child list
// that differs from the group, and a candidate with the wrong member count.
#[test]
fn candidate_binding_refuses_truncation_range_and_member_mismatch() -> super::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{bind_candidate, plan, Error};

    let base = super::base()?;
    let tree = plan(&base, &super::inputs(&base), super::bounds()).map_err(|_| "tree")?;
    let leaves: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|node| node.leaf.clone())
        .collect();
    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: tree.epoch,
        content: super::super::support::id(70),
        manifest: super::super::support::id(71),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: 10,
        until: 10,
        compiler_version: super::super::support::id(72),
        compiler_config: super::super::support::id(73),
        policy: tree.policy,
        authority: tree.authority,
        tests: vec![super::super::support::id(74)],
        known_loss: "raw detail omitted".into(),
        uncertainty: "not verified truth".into(),
        generation: None,
    };
    assert_eq!(bind_candidate(&tree, 2, &candidate), Ok(()));

    // A group cannot be bound through a plan that names the same root twice.
    let mut duplicate_root = tree.clone();
    duplicate_root.roots.push(2);
    assert_eq!(
        bind_candidate(&duplicate_root, 2, &candidate),
        Err(Error::Coverage)
    );

    let mut truncated = tree.clone();
    truncated.truncated = true;
    assert_eq!(
        bind_candidate(&truncated, 2, &candidate),
        Err(Error::Coverage)
    );

    let mut query_truncated = tree.clone();
    query_truncated.query_truncated = true;
    assert_eq!(
        bind_candidate(&query_truncated, 2, &candidate),
        Err(Error::Coverage)
    );

    assert_eq!(bind_candidate(&tree, 0, &candidate), Err(Error::Coverage));

    let mut rebounded = candidate.clone();
    rebounded.from = 5;
    assert_eq!(bind_candidate(&tree, 2, &rebounded), Err(Error::Coverage));
    let mut changed_until = candidate.clone();
    changed_until.until = 11;
    assert_eq!(
        bind_candidate(&tree, 2, &changed_until),
        Err(Error::Coverage)
    );

    let mut wrong_child = candidate.clone();
    wrong_child.children[0] = super::super::support::id(90);
    assert_eq!(bind_candidate(&tree, 2, &wrong_child), Err(Error::Coverage));
    let mut wrong_leaf = candidate.clone();
    wrong_leaf.leaves[0].chronology += 1;
    assert_eq!(bind_candidate(&tree, 2, &wrong_leaf), Err(Error::Coverage));

    let mut short = candidate.clone();
    short.leaves.pop();
    short.children.pop();
    assert_eq!(bind_candidate(&tree, 2, &short), Err(Error::Coverage));

    let mut empty = candidate.clone();
    empty.leaves.clear();
    empty.children.clear();
    assert_eq!(bind_candidate(&tree, 0, &empty), Err(Error::Coverage));

    let mut extra_child = candidate.clone();
    extra_child.children.push(super::super::support::id(91));
    assert_eq!(bind_candidate(&tree, 2, &extra_child), Err(Error::Coverage));
    let mut extra_leaf = candidate.clone();
    extra_leaf.leaves.push(extra_leaf.leaves[0].clone());
    assert_eq!(bind_candidate(&tree, 2, &extra_leaf), Err(Error::Coverage));
    Ok(())
}

// Binding first applies the candidate's own structural validation: an absent
// identity or epoch, missing tests, or an empty loss or uncertainty statement
// is refused exactly as zoom planning refuses it.
#[test]
fn candidate_binding_refuses_a_structurally_invalid_candidate() -> super::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{bind_candidate, plan, Error};

    let base = super::base()?;
    let tree = plan(&base, &super::inputs(&base), super::bounds()).map_err(|_| "tree")?;
    let leaves: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|node| node.leaf.clone())
        .collect();
    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: tree.epoch,
        content: super::super::support::id(70),
        manifest: super::super::support::id(71),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: 10,
        until: 10,
        compiler_version: super::super::support::id(72),
        compiler_config: super::super::support::id(73),
        policy: tree.policy,
        authority: tree.authority,
        tests: vec![super::super::support::id(74)],
        known_loss: "raw detail omitted".into(),
        uncertainty: "not verified truth".into(),
        generation: None,
    };
    assert_eq!(bind_candidate(&tree, 2, &candidate), Ok(()));

    let absent = super::super::support::id(0);
    let mut cases = Vec::new();
    let mut content = candidate.clone();
    content.content = absent;
    cases.push(content);
    let mut manifest = candidate.clone();
    manifest.manifest = absent;
    cases.push(manifest);
    let mut epoch = candidate.clone();
    epoch.epoch = super::super::support::epoch(0);
    cases.push(epoch);
    let mut authority = candidate.clone();
    authority.authority = absent;
    cases.push(authority);
    let mut compiler_version = candidate.clone();
    compiler_version.compiler_version = absent;
    cases.push(compiler_version);
    let mut compiler_config = candidate.clone();
    compiler_config.compiler_config = absent;
    cases.push(compiler_config);
    let mut tests = candidate.clone();
    tests.tests.clear();
    cases.push(tests);
    let mut known_loss = candidate.clone();
    known_loss.known_loss.clear();
    cases.push(known_loss);
    let mut uncertainty = candidate;
    uncertainty.uncertainty.clear();
    cases.push(uncertainty);
    for case in cases {
        assert_eq!(bind_candidate(&tree, 2, &case), Err(Error::Coverage));
    }
    Ok(())
}

// Binding permits the declared 64-leaf maximum but rejects a 65-leaf candidate.
#[test]
fn candidate_binding_accepts_exactly_sixty_four_leaves() -> super::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{bind_candidate, plan, Error, Node};

    let base = super::base()?;
    let tree = plan(&base, &super::inputs(&base), super::bounds()).map_err(|_| "tree")?;
    for count in [64usize, 65] {
        let leaves: Vec<_> = (0..count)
            .map(
                |index| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: super::super::support::id(
                        u8::try_from(index + 1).expect("child index fits u8"),
                    ),
                    source: super::super::support::id(
                        u8::try_from(index + 100).expect("source index fits u8"),
                    ),
                    start_bytes: 0,
                    end_bytes: 1,
                    chronology: i64::try_from(index).expect("chronology fits i64"),
                },
            )
            .collect();
        let mut nodes: Vec<_> = leaves
            .iter()
            .map(|leaf| Node {
                children: Vec::new(),
                leaf: Some(leaf.clone()),
                from: leaf.chronology,
                until: leaf.chronology,
            })
            .collect();
        let root = u32::try_from(nodes.len()).map_err(|_| "group index")?;
        nodes.push(Node {
            children: (0..root).collect(),
            leaf: None,
            from: 0,
            until: i64::try_from(count - 1).map_err(|_| "last chronology")?,
        });
        let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
            epoch: tree.epoch,
            content: super::super::support::id(70),
            manifest: super::super::support::id(71),
            children: leaves.iter().map(|leaf| leaf.child).collect(),
            leaves,
            from: 0,
            until: i64::try_from(count - 1).map_err(|_| "last chronology")?,
            compiler_version: super::super::support::id(72),
            compiler_config: super::super::support::id(73),
            policy: tree.policy,
            authority: tree.authority,
            tests: vec![super::super::support::id(74)],
            known_loss: "raw detail omitted".into(),
            uncertainty: "not verified truth".into(),
            generation: None,
        };
        let mut bounded_tree = tree.clone();
        bounded_tree.nodes = nodes;
        bounded_tree.roots = vec![root];
        if count == 64 {
            assert_eq!(bind_candidate(&bounded_tree, root, &candidate), Ok(()));
        } else {
            assert_eq!(
                bind_candidate(&bounded_tree, root, &candidate),
                Err(Error::Coverage)
            );
        }
    }
    Ok(())
}

// Candidate binding walks every descendant through nested groups in child order.
#[test]
fn candidate_binding_traverses_nested_group_descendants() -> super::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{bind_candidate, plan};

    let mut base = super::base()?;
    let template = base.image.selected[0].clone();
    let records = [
        super::super::support::record("nested-a", 11)?,
        super::super::support::record("nested-b", 12)?,
        super::super::support::record("nested-c", 13)?,
        super::super::support::record("nested-d", 14)?,
    ];
    base.query_records = records.to_vec();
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

    let mut limits = super::bounds();
    limits.leaf_count = 4;
    limits.context_tokens = 200;
    limits.total_work_count = 20;
    let tree = plan(&base, &super::inputs(&base), limits).map_err(|_| "nested plan")?;
    assert_eq!(tree.nodes.len(), 7);
    let group = *tree.roots.first().ok_or("nested root")?;
    let leaves: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|node| node.leaf.clone())
        .collect();
    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: tree.epoch,
        content: super::super::support::id(70),
        manifest: super::super::support::id(71),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: tree.nodes[group as usize].from,
        until: tree.nodes[group as usize].until,
        compiler_version: super::super::support::id(72),
        compiler_config: super::super::support::id(73),
        policy: tree.policy,
        authority: tree.authority,
        tests: vec![super::super::support::id(74)],
        known_loss: "raw detail omitted".into(),
        uncertainty: "not verified truth".into(),
        generation: None,
    };
    assert_eq!(bind_candidate(&tree, group, &candidate), Ok(()));
    Ok(())
}
