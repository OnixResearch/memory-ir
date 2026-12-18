struct Selection<'a> {
    nodes: alloc::vec::Vec<super::Node>,
    roots: alloc::vec::Vec<u32>,
    exclusions: alloc::vec::Vec<super::Exclusion>,
    covered: alloc::vec::Vec<&'a neural_stream_memory_ir_contracts_core::ArtifactId>,
    work_count: u32,
    is_truncated: bool,
}

fn validate_inputs(
    base: &crate::summary_zoom::Plan,
    inputs: &[super::Input],
) -> Result<(), super::Error> {
    if base.query_records.len() != inputs.len() {
        return Err(super::Error::Bounds);
    }
    for (record, input) in base.query_records.iter().zip(inputs) {
        if record.artifact_id != input.artifact {
            return Err(super::Error::Input);
        }
        if input.leaf.as_ref().is_some_and(|leaf| {
            leaf.source != record.content_identity
                || record.valid_time.from != Some(leaf.chronology)
                || leaf.start_bytes >= leaf.end_bytes
                || leaf.child.digest_bytes() == [0; 32]
        }) {
            return Err(super::Error::Input);
        }
    }
    debug_assert_eq!(base.query_records.len(), inputs.len());
    debug_assert!(base
        .query_records
        .iter()
        .zip(inputs)
        .all(|(record, input)| record.artifact_id == input.artifact));
    Ok(())
}

fn include_leaf<'a>(
    mut selection: Selection<'a>,
    record: &'a neural_stream_memory_ir_query_core::query::Record,
    leaf: &crate::summary_zoom::RawLeaf,
) -> Result<Selection<'a>, super::Error> {
    let node_index = u32::try_from(selection.nodes.len()).map_err(|_| super::Error::Bounds)?;
    selection.roots.push(node_index);
    selection.nodes.push(super::Node {
        children: alloc::vec![],
        leaf: Some(leaf.clone()),
        from: leaf.chronology,
        until: leaf.chronology,
    });
    selection.covered.push(&record.artifact_id);
    Ok(selection)
}

fn select_leaf<'a>(
    base: &'a crate::summary_zoom::Plan,
    index: usize,
    input: &super::Input,
    bounds: super::Bounds,
    mut selection: Selection<'a>,
) -> Result<Selection<'a>, super::Error> {
    debug_assert_eq!(selection.roots.len(), selection.covered.len());
    debug_assert!(selection.work_count <= bounds.total_work_count);
    let record = &base.query_records[index];
    let chronology = record.valid_time.from;
    let dependencies = base
        .selected_dependencies
        .iter()
        .find(|(artifact, _)| artifact == &record.artifact_id)
        .ok_or(super::Error::Dependency)?;
    if dependencies
        .1
        .iter()
        .any(|dependency| !selection.covered.contains(&dependency))
    {
        selection.exclusions.push(super::Exclusion {
            artifact: input.artifact.clone(),
            reason: super::Reason::Truncated,
            chronology,
        });
        selection.is_truncated = true;
        return Ok(selection);
    }
    let Some(leaf) = &input.leaf else {
        selection.exclusions.push(super::Exclusion {
            artifact: input.artifact.clone(),
            reason: super::Reason::Unavailable,
            chronology,
        });
        return Ok(selection);
    };
    include_leaf(selection, record, leaf)
}

fn complete_leaves<'a>(
    prepared: super::Prepared<'a>,
    inputs: &[super::Input],
) -> Result<Selection<'a>, super::Error> {
    let reserved_leaf_items = prepared.selected_indices.len();
    let base = prepared.base;
    let bounds = prepared.bounds;
    let mut selection = Selection {
        nodes: alloc::vec::Vec::with_capacity(reserved_leaf_items.saturating_mul(2)),
        roots: alloc::vec::Vec::with_capacity(reserved_leaf_items),
        exclusions: prepared.query_exclusions,
        covered: alloc::vec::Vec::with_capacity(reserved_leaf_items),
        work_count: prepared.work_count,
        is_truncated: prepared.is_truncated,
    };
    for decision in prepared.decisions {
        if let super::preflight::Decision::Selected(index) = decision {
            let index = usize::try_from(index).map_err(|_| super::Error::Bounds)?;
            selection = select_leaf(base, index, &inputs[index], bounds, selection)?;
            continue;
        }
        let super::preflight::Decision::Excluded(exclusion) = decision else {
            return Err(super::Error::Coverage);
        };
        selection.exclusions.push(exclusion);
    }
    debug_assert_eq!(selection.roots.len(), selection.nodes.len());
    debug_assert!(selection.work_count <= bounds.total_work_count);
    Ok(selection)
}

fn group_nodes<'a>(
    mut selection: Selection<'a>,
    bounds: super::Bounds,
) -> Result<Selection<'a>, super::Error> {
    if bounds.depth_count == 0 || selection.roots.len() < 2 {
        return Ok(selection);
    }
    let mut next = alloc::vec::Vec::with_capacity(selection.roots.len());
    let fanout = usize::from(bounds.fanout_count);
    for _ in 0..bounds.depth_count {
        if selection.roots.len() < 2 {
            break;
        }
        next.clear();
        for chunk in selection.roots.chunks(fanout) {
            if chunk.len() == 1 || selection.work_count >= bounds.total_work_count {
                next.extend_from_slice(chunk);
                if chunk.len() > 1 {
                    selection.is_truncated = true;
                }
                continue;
            }
            let index = u32::try_from(selection.nodes.len()).map_err(|_| super::Error::Bounds)?;
            let first = usize::try_from(chunk[0]).map_err(|_| super::Error::Bounds)?;
            let last = usize::try_from(*chunk.last().ok_or(super::Error::Coverage)?)
                .map_err(|_| super::Error::Bounds)?;
            let from = selection.nodes[first].from;
            let until = selection.nodes[last].until;
            let has_excluded_member = selection.exclusions.iter().any(|excluded| {
                excluded
                    .chronology
                    .is_some_and(|time| from <= time && time <= until)
            });
            if has_excluded_member {
                next.extend_from_slice(chunk);
                continue;
            }
            selection.nodes.push(super::Node {
                children: chunk.to_vec(),
                leaf: None,
                from,
                until,
            });
            next.push(index);
            selection.work_count = selection.work_count.saturating_add(1);
        }
        core::mem::swap(&mut selection.roots, &mut next);
    }
    debug_assert!(selection.work_count <= bounds.total_work_count);
    debug_assert!(selection
        .roots
        .iter()
        .all(|root| { usize::try_from(*root).is_ok_and(|index| index < selection.nodes.len()) }));
    Ok(selection)
}

/// Finish a bounded read set using only the independently verified source spans.
/// Missing leaves and descendants without admitted dependencies remain audit-only.
pub fn complete(
    prepared: super::Prepared<'_>,
    inputs: &[super::Input],
) -> Result<super::Plan, super::Error> {
    let base = prepared.base;
    let bounds = prepared.bounds;
    validate_inputs(base, inputs)?;
    let selection = complete_leaves(prepared, inputs)?;
    let selection = group_nodes(selection, bounds)?;
    super::validate_manifest(
        &selection.nodes,
        &selection.roots,
        inputs,
        &selection.exclusions,
        base.query_complete && !base.query_truncated,
    )?;
    debug_assert!(selection.work_count <= bounds.total_work_count);
    debug_assert!(
        selection
            .nodes
            .iter()
            .filter(|node| node.leaf.is_some())
            .count()
            <= usize::from(bounds.leaf_count)
    );
    Ok(super::Plan {
        epoch: base.epoch,
        principal: base.query.principal_identity,
        policy: base.query.policy_identity,
        authority: base.query.authority_decision_identity,
        nodes: selection.nodes,
        roots: selection.roots,
        exclusions: selection.exclusions,
        query_truncated: !base.query_complete || base.query_truncated,
        truncated: selection.is_truncated,
        work_count: selection.work_count,
    })
}

/// Partition exact page records selected by the accepted dependency-safe image.
/// Query and image exclusions are privileged; partial scans never claim completeness.
pub fn plan(
    base: &crate::summary_zoom::Plan,
    inputs: &[super::Input],
    bounds: super::Bounds,
) -> Result<super::Plan, super::Error> {
    complete(super::prepare(base, bounds)?, inputs)
}
