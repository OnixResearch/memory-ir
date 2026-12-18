#[test]
fn absent_and_hidden_exclusions_share_coarse_view_not_audit() -> super::TestResult {
    let mut empty = super::base()?;
    empty.query_records.clear();
    empty.image.selected.clear();
    empty.selected_dependencies.clear();
    let absent =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&empty, &[], super::bounds())
            .map_err(|_| "missing")?;
    empty
        .query_exclusions
        .push(neural_stream_memory_ir_query_core::query::Exclusion {
            artifact_id: super::super::support::record("hidden", 55)?.artifact_id,
            reason: neural_stream_memory_ir_query_core::query::ExclusionReason::Sensitivity,
        });
    let hidden =
        neural_stream_memory_ir_core::summary_zoom::coverage::plan(&empty, &[], super::bounds())
            .map_err(|_| "hidden")?;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&absent),
        neural_stream_memory_ir_core::summary_zoom::coverage::Visibility::Unavailable
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&absent),
        neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&hidden)
    );
    assert!(absent.exclusions.is_empty());
    assert_eq!(hidden.exclusions.len(), 1);
    assert_eq!(
        hidden.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Query
    );
    Ok(())
}

// The coarse view is available only for a plan whose tree and audit exclusions
// pass the checks every coverage manifest must pass: a tree validate_nodes
// refuses, a group over a located excluded member, or one child named by two
// leaves is unavailable even when nothing is truncated.
#[test]
fn malformed_tree_is_never_available() -> super::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::coverage::{
        plan, validate_nodes, visibility, Error, Exclusion, Reason, Visibility,
    };

    let base = super::base()?;
    let tree = plan(&base, &super::inputs(&base), super::bounds()).map_err(|_| "tree")?;
    assert_eq!(visibility(&tree), Visibility::Available);
    let mut repeated_root = tree.clone();
    repeated_root.roots = vec![2, 2];
    let mut shifted_group = tree.clone();
    shifted_group.nodes[2].from = 9;
    let mut missing_root = tree.clone();
    missing_root.roots = vec![7];
    for malformed in [repeated_root, shifted_group, missing_root] {
        assert_eq!(
            validate_nodes(&malformed.nodes, &malformed.roots),
            Err(Error::Coverage)
        );
        assert_eq!(visibility(&malformed), Visibility::Unavailable);
    }

    // Both leaves and the group lie at chronology 10. A located exclusion there
    // falls inside the group; one at 11 does not.
    let excluded = |chronology: i64| -> super::super::support::Fixture<Exclusion> {
        Ok(Exclusion {
            artifact: super::super::support::record("hidden-two", 56)?.artifact_id,
            reason: Reason::Truncated,
            chronology: Some(chronology),
        })
    };
    let mut outside = tree.clone();
    outside.exclusions.push(excluded(11)?);
    assert_eq!(visibility(&outside), Visibility::Available);
    let mut spanning = tree.clone();
    spanning.exclusions.push(excluded(10)?);
    let mut shared_child = tree;
    let first_child = shared_child.nodes[0]
        .leaf
        .as_ref()
        .ok_or("first leaf")?
        .child;
    shared_child.nodes[1]
        .leaf
        .as_mut()
        .ok_or("second leaf")?
        .child = first_child;
    for malformed in [spanning, shared_child] {
        assert_eq!(validate_nodes(&malformed.nodes, &malformed.roots), Ok(()));
        assert_eq!(visibility(&malformed), Visibility::Unavailable);
    }
    Ok(())
}
