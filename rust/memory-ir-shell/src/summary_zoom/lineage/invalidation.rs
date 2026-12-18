//! Application-owned complete graph observation, never a cache authority.

/// Graph facts at the exact read epoch. The adapter must include retained
/// predecessors, supersession edges, retraction statuses, and verified
/// child-to-candidate/cache edges and independent complete child witnesses
/// from immutable manifests and cache inventory, not just the filtered
/// principal-facing query page.
pub trait GraphPort {
    /// Read the complete bounded repository graph at this authorized epoch.
    /// A missing, partial, or unverifiable graph must return an error.
    fn read_graph(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        super::lineage::Error,
    >;
}

/// Restricted dry-run plan for the changed root and its exact dependent
/// closure. The returned plan excludes its root from `steps`; consumers MUST
/// disable or re-evaluate `retracted_artifact` as well as every step before
/// exposing a cached projection. Its IDs are not principal-facing output.
pub fn plan_affected<Host: GraphPort>(
    host: &mut Host,
    read_plan: &neural_stream_memory_ir_query_core::query::Plan,
    changed: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<neural_stream_memory_ir_planner_core::InvalidationPlan, super::lineage::Error> {
    let graph = host.read_graph(read_plan)?;
    neural_stream_memory_ir_core::summary_zoom::invalidation::validate(&graph, read_plan.epoch)
        .map_err(|_| super::lineage::Error::Unavailable)?;
    neural_stream_memory_ir_core::summary_zoom::invalidation::affected(&graph, changed)
        .map_err(|_| super::lineage::Error::Unavailable)
}

/// Check exact source versions against the graph of the read epoch, including
/// when content came from a retained historical epoch or an accelerated cache.
pub(crate) fn check<Host: GraphPort>(
    host: &mut Host,
    read_plan: &neural_stream_memory_ir_query_core::query::Plan,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> Result<(), super::lineage::Error> {
    let graph = host.read_graph(read_plan)?;
    let checked = if let [record] = records {
        let source = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
            artifact: record.artifact_id.clone(),
            content: record.content_identity,
        };
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            read_plan.epoch,
            core::slice::from_ref(&source),
        )
    } else {
        let sources: Vec<_> = records
            .iter()
            .map(
                |record| neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
                    artifact: record.artifact_id.clone(),
                    content: record.content_identity,
                },
            )
            .collect();
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            read_plan.epoch,
            &sources,
        )
    };
    checked.map_err(|_| super::lineage::Error::Unavailable)?;
    debug_assert_eq!(graph.epoch, read_plan.epoch);
    debug_assert!(!records.is_empty());
    debug_assert!(records.iter().all(|record| {
        graph.versions.iter().any(|version| {
            version.artifact == record.artifact_id && version.content == record.content_identity
        })
    }));
    Ok(())
}

fn raw_content(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    leaf: u16,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::lineage::Error> {
    let order = candidate
        .generation
        .as_ref()
        .and_then(|generation| generation.raw_order.get(usize::from(leaf)))
        .ok_or(super::lineage::Error::Unavailable)?;
    records
        .get(usize::from(*order))
        .filter(|record| &record.artifact_id == artifact)
        .map(|record| record.content_identity)
        .ok_or(super::lineage::Error::Unavailable)
}

fn bound_input(
    input: &neural_stream_memory_ir_core::summary_zoom::generation::InputChild,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> Result<
    neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource,
    super::lineage::Error,
> {
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(input.artifact())
        .map_err(|_| super::lineage::Error::Unavailable)?;
    let content = match input {
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
            leaf, ..
        } => raw_content(candidate, records, &artifact, *leaf)?,
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
            content,
            ..
        } => *content,
    };
    Ok(neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource { artifact, content })
}

fn bound_inputs(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> Result<
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource>,
    super::lineage::Error,
> {
    candidate
        .generation
        .as_ref()
        .map(|generation| &generation.input_children)
        .into_iter()
        .flatten()
        .map(|input| bound_input(input, candidate, records))
        .collect()
}

/// Require the original canonical candidate's complete direct source edges,
/// in addition to current node and descendant versions, at the read epoch.
pub(crate) fn check_candidate<Host: GraphPort>(
    host: &mut Host,
    read_plan: &neural_stream_memory_ir_query_core::query::Plan,
    node: &neural_stream_memory_ir_query_core::query::Record,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), super::lineage::Error> {
    let graph = host.read_graph(read_plan)?;
    let sources: Vec<_> = records
        .iter()
        .map(
            |record| neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
                artifact: record.artifact_id.clone(),
                content: record.content_identity,
            },
        )
        .collect();
    let bound_node = neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource {
        artifact: node.artifact_id.clone(),
        content: node.content_identity,
    };
    let actual_inputs = bound_inputs(candidate, records)?;
    neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
        &graph,
        read_plan.epoch,
        core::slice::from_ref(&bound_node),
    )
    .and_then(|_| {
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_candidate_lineage(
            &graph,
            &node.artifact_id,
            &sources,
        )
    })
    .and_then(|_| {
        neural_stream_memory_ir_core::summary_zoom::invalidation::require_current(
            &graph,
            read_plan.epoch,
            &sources,
        )
    })
    .and_then(|_| {
        if actual_inputs.is_empty() {
            if graph
                .generated_witnesses
                .iter()
                .any(|witness| witness.dependent == node.artifact_id)
            {
                return Err(neural_stream_memory_ir_core::summary_zoom::invalidation::Error::Graph);
            }
            Ok(())
        } else {
            neural_stream_memory_ir_core::summary_zoom::invalidation::require_generated_lineage(
                &graph,
                &node.artifact_id,
                &actual_inputs,
            )
        }
    })
    .map_err(|_| super::lineage::Error::Unavailable)?;
    debug_assert_eq!(graph.epoch, read_plan.epoch);
    debug_assert!(graph.witnesses.iter().any(|witness| {
        witness.dependent == node.artifact_id && witness.children.len() == sources.len()
    }));
    debug_assert!(graph.versions.iter().any(|version| {
        version.artifact == node.artifact_id && version.content == node.content_identity
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::lineage::test_support as support;

    struct GraphFake {
        snapshot: neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    }

    impl super::GraphPort for GraphFake {
        fn read_graph(
            &mut self,
            _plan: &neural_stream_memory_ir_query_core::query::Plan,
        ) -> Result<
            neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
            super::super::lineage::Error,
        > {
            Ok(self.snapshot.clone())
        }
    }

    fn graph(
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
            epoch,
            versions: vec![],
            edges: vec![],
            lineages: vec![],
            witnesses: vec![],
            generated_lineages: vec![],
            generated_witnesses: vec![],
        }
    }

    // Rule: the graph used for an affected closure must match the authorized read epoch.
    #[test]
    fn plan_affected_rejects_graph_from_another_epoch() {
        let plan = support::plan();
        let changed = support::artifact("source-a");
        let mut snapshot = graph(support::epoch(8));
        snapshot.versions.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: changed.clone(),
                content: support::identity(10),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
            },
        );
        let mut host = GraphFake { snapshot };
        let result = super::plan_affected(&mut host, &plan, &changed);
        support::assert_error(result, support::ErrorKind::Unavailable);
    }

    fn unexpected_generated_graph(
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        node: &neural_stream_memory_ir_query_core::query::Record,
        first: &neural_stream_memory_ir_query_core::query::Record,
        second: &neural_stream_memory_ir_query_core::query::Record,
    ) -> neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
        let mut snapshot = graph(plan.epoch);
        snapshot.versions = vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: node.artifact_id.clone(),
                content: node.content_identity,
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind:
                    neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
            },
        ];
        let children = vec![first.artifact_id.clone(), second.artifact_id.clone()];
        for source in [first, second] {
            snapshot.versions.push(
                neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                    artifact: source.artifact_id.clone(),
                    content: source.content_identity,
                    status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                    kind:
                        neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
                },
            );
        }
        let lineages: Vec<_> = children
            .iter()
            .map(
                |child| neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                    child: child.clone(),
                    dependent: node.artifact_id.clone(),
                },
            )
            .collect();
        snapshot.lineages = lineages.clone();
        snapshot.witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: node.artifact_id.clone(),
                children: children.clone(),
            },
        );
        snapshot.generated_lineages = lineages;
        snapshot.generated_witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: node.artifact_id.clone(),
                children,
            },
        );
        snapshot
    }

    // Rule: a candidate without generation inputs cannot have a generated-child witness.
    #[test]
    fn check_candidate_rejects_unexpected_generated_witness() {
        let plan = support::plan();
        let node = support::record("candidate-a", support::identity(11), 10);
        let first = support::record("source-a", support::identity(10), 10);
        let second = support::record("source-b", support::identity(13), 11);
        let candidate = support::candidate(vec![
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: support::identity(12),
                source: first.content_identity,
                start_bytes: 0,
                end_bytes: 1,
                chronology: 10,
            },
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: support::identity(14),
                source: second.content_identity,
                start_bytes: 0,
                end_bytes: 1,
                chronology: 11,
            },
        ]);
        let mut host = GraphFake {
            snapshot: unexpected_generated_graph(&plan, &node, &first, &second),
        };
        support::assert_error(
            super::check_candidate(&mut host, &plan, &node, &[first, second], &candidate),
            support::ErrorKind::Unavailable,
        );
    }
}
