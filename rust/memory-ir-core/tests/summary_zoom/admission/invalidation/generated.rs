fn generated_graph() -> super::super::support::Fixture<
    neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
> {
    let mut graph = super::fixtures::snapshot()?;
    let zoom = super::fixtures::artifact("zoom")?;
    let child = super::fixtures::artifact("parent")?;
    let right = super::fixtures::artifact("right")?;
    graph.versions.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: zoom.clone(),
            content: super::super::support::id(80),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
        },
    );
    for source in [super::fixtures::artifact("left")?, right.clone()] {
        graph.lineages.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: source,
                dependent: zoom.clone(),
            },
        );
    }
    graph.witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: zoom.clone(),
            children: vec![super::fixtures::artifact("left")?, right.clone()],
        },
    );
    graph.generated_lineages.extend([
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: child.clone(),
            dependent: zoom.clone(),
        },
        neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
            child: right.clone(),
            dependent: zoom.clone(),
        },
    ]);
    graph.generated_witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: zoom,
            children: vec![child, right],
        },
    );
    Ok(graph)
}

#[test]
fn generated_child_withdrawal_and_missing_witness_disable_parent_with_current_raw_leaves(
) -> super::super::support::TestResult {
    let mut graph = generated_graph()?;
    let zoom = super::fixtures::artifact("zoom")?;
    let child = super::fixtures::artifact("parent")?;
    let right = super::fixtures::artifact("right")?;
    let inputs = [
        neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
            artifact: child.clone(),
            content: super::super::support::id(3),
        },
        neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
            artifact: right.clone(),
            content: super::super::support::id(2),
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
            &graph, &zoom, &inputs,
        ),
        Ok(())
    );
    let affected =
        neural_stream_memory_ir_core::summary_zoom::invalidation::affected(&graph, &child)
            .map_err(|_| "generated closure")?;
    assert!(affected.steps.iter().any(|step| step.artifact_id == zoom));
    // A replacement of the observed child's bytes changes its content
    // identity without changing either raw descendant or the two child IDs.
    graph.versions[2].content = super::super::support::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
            &graph, &zoom, &inputs,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    graph.versions[2].content = super::super::support::id(3);
    assert_withdrawn_generated_witness(&mut graph, &zoom, child, right, &inputs)
}

#[test]
fn generated_lineage_requires_exactly_two_inputs() -> super::super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_generated_lineage, BoundSource, Error,
    };

    let graph = generated_graph()?;
    let zoom = super::fixtures::artifact("zoom")?;
    let left = BoundSource {
        artifact: super::fixtures::artifact("parent")?,
        content: super::super::support::id(3),
    };
    let right = BoundSource {
        artifact: super::fixtures::artifact("right")?,
        content: super::super::support::id(2),
    };
    assert_eq!(
        require_generated_lineage(&graph, &zoom, core::slice::from_ref(&left)),
        Err(Error::Graph)
    );
    assert_eq!(
        require_generated_lineage(&graph, &zoom, &[left.clone(), right.clone(), left]),
        Err(Error::Graph)
    );
    Ok(())
}

// The invalid epoch is reported before an absent requested generated witness.
#[test]
fn generated_lineage_preserves_absent_epoch_error_precedence() -> super::super::support::TestResult
{
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        require_generated_lineage, BoundSource, Error,
    };

    let mut graph = generated_graph()?;
    graph.epoch = super::super::support::epoch(0);
    graph.generated_witnesses.clear();
    let zoom = super::fixtures::artifact("zoom")?;
    let inputs = [
        BoundSource {
            artifact: super::fixtures::artifact("parent")?,
            content: super::super::support::id(3),
        },
        BoundSource {
            artifact: super::fixtures::artifact("right")?,
            content: super::super::support::id(2),
        },
    ];
    assert_eq!(
        require_generated_lineage(&graph, &zoom, &inputs),
        Err(Error::Epoch)
    );
    Ok(())
}

#[test]
fn generated_witnesses_must_be_unique_and_complete() -> super::super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{validate, Error};

    let mut graph = generated_graph()?;
    graph
        .generated_witnesses
        .push(graph.generated_witnesses[0].clone());
    assert_eq!(validate(&graph, graph.epoch), Err(Error::Graph));

    let mut graph = generated_graph()?;
    graph.generated_witnesses[0].children.pop();
    assert_eq!(validate(&graph, graph.epoch), Err(Error::Graph));
    Ok(())
}

// Raw and generated witness children bind to the same dependent's exact edges.
#[test]
fn raw_and_generated_witness_edges_bind_both_endpoints() -> super::super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::invalidation::{
        validate, Error, Lineage, Witness,
    };

    let mut raw_child = super::fixtures::snapshot()?;
    raw_child.lineages[0].child = super::fixtures::artifact("right")?;
    assert_eq!(validate(&raw_child, raw_child.epoch), Err(Error::Graph));

    let mut raw_dependent = super::fixtures::snapshot()?;
    raw_dependent.lineages[0].child = super::fixtures::artifact("right")?;
    raw_dependent.lineages[3].child = super::fixtures::artifact("left")?;
    raw_dependent.witnesses[1].children[1] = super::fixtures::artifact("left")?;
    assert_eq!(
        validate(&raw_dependent, raw_dependent.epoch),
        Err(Error::Graph)
    );

    let mut generated_child = generated_graph()?;
    generated_child.generated_lineages[0].child = super::fixtures::artifact("root")?;
    assert_eq!(
        validate(&generated_child, generated_child.epoch),
        Err(Error::Graph)
    );

    let mut generated_dependent = generated_graph()?;
    let parent = super::fixtures::artifact("parent")?;
    let replacement = super::fixtures::artifact("replacement")?;
    let root = super::fixtures::artifact("root")?;
    generated_dependent.generated_lineages[0].child = root.clone();
    generated_dependent.generated_lineages.extend([
        Lineage {
            child: parent.clone(),
            dependent: root.clone(),
        },
        Lineage {
            child: replacement.clone(),
            dependent: root.clone(),
        },
    ]);
    generated_dependent.generated_witnesses.push(Witness {
        dependent: root,
        children: vec![parent, replacement],
    });
    assert_eq!(
        validate(&generated_dependent, generated_dependent.epoch),
        Err(Error::Graph)
    );
    Ok(())
}

fn assert_withdrawn_generated_witness(
    graph: &mut neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    zoom: &neural_stream_memory_ir_contracts_core::ArtifactId,
    child: neural_stream_memory_ir_contracts_core::ArtifactId,
    right: neural_stream_memory_ir_contracts_core::ArtifactId,
    inputs: &[neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource],
) -> super::super::support::TestResult {
    graph.versions[2].status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
            graph, zoom, inputs,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Stale)
    );
    graph.versions[2].status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Active;
    graph.generated_witnesses.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
            graph, zoom, inputs,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    graph.generated_witnesses.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: zoom.clone(),
            children: vec![child, right],
        },
    );
    // A missing raw descendant cannot be concealed by the still-current
    // generated child: the independent raw witness no longer closes.
    graph.versions.remove(0);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
            graph,
            &super::fixtures::artifact("zoom")?,
            inputs,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph)
    );
    Ok(())
}
