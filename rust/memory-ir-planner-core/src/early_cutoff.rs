//! Per-partition BLAKE3 fact-set early-cutoff invalidation planning.
//!
//! When a source note edit replays `mneme-doc` extraction, the caller compares
//! `BLAKE3(canonical_facts_preserves_new)` against `BLAKE3(canonical_facts_preserves_old)`
//! per entity/scope partition via [`PartitionFactDigest`]. Partitions whose digests
//! match hit **early cutoff** and emit zero downstream Datalog, reconciliation, or
//! recall rebuilds, while semantically changed partitions invalidate only their
//! transitive downstream subgraphs in deterministic closure order.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// Prior and candidate BLAKE3 `canonical_facts_preserves` digests for one graph partition.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PartitionFactDigest {
    /// Partition root artifact identity present in the dependency graph.
    pub partition_artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Caller-verified BLAKE3 digest of `canonical_facts_preserves` before the edit.
    pub prior_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Caller-verified BLAKE3 digest of `canonical_facts_preserves` after re-extraction.
    pub new_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl PartitionFactDigest {
    /// Construct a partition digest comparison record.
    #[must_use]
    pub const fn new(
        partition_artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
        prior_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
        new_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self {
            partition_artifact,
            prior_facts_digest,
            new_facts_digest,
        }
    }

    /// Return `true` when the partition's canonical fact-set BLAKE3 digest is unchanged
    /// and therefore eligible for early cutoff.
    #[must_use]
    pub fn is_early_cutoff_hit(&self) -> bool {
        self.prior_facts_digest == self.new_facts_digest
    }

    /// Return `true` when the partition's canonical fact-set BLAKE3 digest changed
    /// and requires downstream invalidation.
    #[must_use]
    pub fn has_semantic_change(&self) -> bool {
        self.prior_facts_digest != self.new_facts_digest
    }
}

/// Per-partition outcome after evaluating canonical fact-set BLAKE3 equality.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EarlyCutoffPartitionStatus {
    /// Fact-set digest matched; downstream Datalog, reconcile, and recall artifacts remain cache hits.
    EarlyCutoffHit,
    /// Fact-set digest changed; downstream subgraph must invalidate and rebuild.
    SemanticInvalidation,
}

/// Recorded early-cutoff decision for one partition.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PartitionCutoffDecision {
    /// Partition root artifact identity.
    pub partition_artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Prior `canonical_facts_preserves` BLAKE3 digest.
    pub prior_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Candidate `canonical_facts_preserves` BLAKE3 digest.
    pub new_facts_digest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Classification of this partition.
    pub status: EarlyCutoffPartitionStatus,
}

/// Pure dry-run invalidation plan produced after per-partition BLAKE3 fact-set early cutoff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EarlyCutoffPlan {
    /// Sorted per-partition early-cutoff decisions.
    pub partition_decisions: Vec<PartitionCutoffDecision>,
    /// Sorted partition roots whose canonical fact-set digest stayed identical (cache hits).
    pub early_cutoff_partitions: Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
    /// Sorted partition roots whose canonical fact-set digest changed.
    pub invalidated_partitions: Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
    /// `true` iff every evaluated partition hit early cutoff, emitting zero downstream rebuilds.
    pub early_cutoff_hit: bool,
    /// Deterministic merged downstream invalidation closure across all semantically changed
    /// partitions, sorted by `(distance, artifact_id)`. Empty when `early_cutoff_hit` is `true`.
    pub steps: Vec<crate::graph::InvalidationStep>,
}

/// Plan deterministic downstream invalidation with per-partition BLAKE3 fact-set early cutoff.
///
/// Unchanged partitions (`prior_facts_digest == new_facts_digest`) hit early cutoff and trigger
/// zero downstream invalidation steps. Semantically changed partitions propagate through the
/// dependency graph via [`crate::plan_invalidation`] and merge deterministically regardless of
/// input slice order.
pub fn plan_fact_set_early_cutoff(
    nodes: &[neural_stream_memory_ir_contracts_core::ArtifactId],
    edges: &[crate::graph::DependencyEdge],
    partitions: &[PartitionFactDigest],
) -> Result<EarlyCutoffPlan, crate::GraphError> {
    let known = crate::planning::validate_graph(nodes, edges)?;
    crate::records::validate_input_limit(crate::records::CountLimit {
        resource: "early_cutoff_partitions",
        observed: crate::records::LocalItemCount::new(partitions.len()),
        limit: crate::records::LocalItemCount::new(crate::planning::MAX_GRAPH_NODES),
        error_limit: crate::planning::MAX_GRAPH_NODES_ERROR,
    })?;

    let mut seen_partitions = BTreeSet::new();
    let mut sorted_partitions = Vec::with_capacity(partitions.len());
    for entry in partitions {
        if !known.contains(&entry.partition_artifact) {
            return Err(crate::GraphError::UnknownRetractionRoot {
                artifact_id: entry.partition_artifact.clone(),
            });
        }
        if !seen_partitions.insert(entry.partition_artifact.clone()) {
            return Err(crate::GraphError::DuplicateNode {
                artifact_id: entry.partition_artifact.clone(),
            });
        }
        sorted_partitions.push(entry.clone());
    }
    sorted_partitions.sort_by(|left, right| left.partition_artifact.cmp(&right.partition_artifact));

    let mut partition_decisions = Vec::with_capacity(sorted_partitions.len());
    let mut early_cutoff_partitions = Vec::new();
    let mut invalidated_partitions = Vec::new();

    for entry in sorted_partitions {
        let status = if entry.is_early_cutoff_hit() {
            early_cutoff_partitions.push(entry.partition_artifact.clone());
            EarlyCutoffPartitionStatus::EarlyCutoffHit
        } else {
            invalidated_partitions.push(entry.partition_artifact.clone());
            EarlyCutoffPartitionStatus::SemanticInvalidation
        };
        partition_decisions.push(PartitionCutoffDecision {
            partition_artifact: entry.partition_artifact,
            prior_facts_digest: entry.prior_facts_digest,
            new_facts_digest: entry.new_facts_digest,
            status,
        });
    }

    if invalidated_partitions.is_empty() {
        return Ok(EarlyCutoffPlan {
            partition_decisions,
            early_cutoff_partitions,
            invalidated_partitions,
            early_cutoff_hit: true,
            steps: Vec::new(),
        });
    }

    let mut merged: BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    > = BTreeMap::new();

    for root in &invalidated_partitions {
        let root_plan = crate::planning::plan_invalidation(nodes, edges, root)?;
        for step in root_plan.steps {
            merge_step(&mut merged, step);
        }
    }

    let mut steps: Vec<crate::graph::InvalidationStep> = merged.into_values().collect();
    steps.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then_with(|| left.artifact_id.cmp(&right.artifact_id))
    });

    Ok(EarlyCutoffPlan {
        partition_decisions,
        early_cutoff_partitions,
        invalidated_partitions,
        early_cutoff_hit: false,
        steps,
    })
}

fn merge_step(
    merged: &mut BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
    incoming: crate::graph::InvalidationStep,
) {
    let key = incoming.artifact_id.clone();
    if let Some(mut existing) = merged.remove(&key) {
        for trigger in incoming.triggers {
            let (updated, _) =
                existing.merge_trigger(incoming.outcome, trigger, incoming.distance);
            existing = updated;
        }
        merged.insert(key, existing);
    } else {
        merged.insert(key, incoming);
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use alloc::vec::Vec;

    use super::*;

    fn id(name: &str) -> neural_stream_memory_ir_contracts_core::ArtifactId {
        match neural_stream_memory_ir_contracts_core::ArtifactId::parse(name) {
            Ok(parsed) => parsed,
            Err(_) => unreachable!("test artifact ids are non-empty"),
        }
    }

    fn digest(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn edge(
        source: &str,
        target: &str,
        relation: crate::graph::RelationKind,
    ) -> crate::graph::DependencyEdge {
        crate::graph::DependencyEdge {
            source: id(source),
            target: id(target),
            relation,
            provenance: crate::graph::EdgeProvenance::Declared,
        }
    }

    fn sample_vault_graph() -> (
        Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
        Vec<crate::graph::DependencyEdge>,
    ) {
        let nodes = vec![
            id("partition:alpha:canonical_facts"),
            id("partition:alpha:datalog_beliefs"),
            id("partition:alpha:reconcile_hypotheses"),
            id("partition:alpha:recall_index"),
            id("partition:beta:canonical_facts"),
            id("partition:beta:datalog_beliefs"),
            id("partition:beta:reconcile_hypotheses"),
            id("partition:beta:recall_index"),
            id("shared:global_summary"),
        ];
        let edges = vec![
            edge(
                "partition:alpha:canonical_facts",
                "partition:alpha:datalog_beliefs",
                crate::graph::RelationKind::DerivedFrom,
            ),
            edge(
                "partition:alpha:datalog_beliefs",
                "partition:alpha:reconcile_hypotheses",
                crate::graph::RelationKind::DerivedFrom,
            ),
            edge(
                "partition:alpha:datalog_beliefs",
                "partition:alpha:recall_index",
                crate::graph::RelationKind::Supports,
            ),
            edge(
                "partition:alpha:reconcile_hypotheses",
                "shared:global_summary",
                crate::graph::RelationKind::Supports,
            ),
            edge(
                "partition:beta:canonical_facts",
                "partition:beta:datalog_beliefs",
                crate::graph::RelationKind::DerivedFrom,
            ),
            edge(
                "partition:beta:datalog_beliefs",
                "partition:beta:reconcile_hypotheses",
                crate::graph::RelationKind::DerivedFrom,
            ),
            edge(
                "partition:beta:datalog_beliefs",
                "partition:beta:recall_index",
                crate::graph::RelationKind::Supports,
            ),
            edge(
                "partition:beta:reconcile_hypotheses",
                "shared:global_summary",
                crate::graph::RelationKind::DerivedFrom,
            ),
        ];
        (nodes, edges)
    }

    #[test]
    fn non_semantic_edit_hits_early_cutoff_with_zero_downstream_rebuilds() {
        let (nodes, edges) = sample_vault_graph();
        let partitions = vec![
            PartitionFactDigest::new(
                id("partition:alpha:canonical_facts"),
                digest(0x11),
                digest(0x11),
            ),
            PartitionFactDigest::new(
                id("partition:beta:canonical_facts"),
                digest(0x22),
                digest(0x22),
            ),
        ];

        let plan = plan_fact_set_early_cutoff(&nodes, &edges, &partitions);
        assert!(plan.is_ok());
        if let Ok(plan) = plan {
            assert!(plan.early_cutoff_hit);
            assert!(plan.steps.is_empty());
            assert!(plan.invalidated_partitions.is_empty());
            assert_eq!(
                plan.early_cutoff_partitions,
                vec![
                    id("partition:alpha:canonical_facts"),
                    id("partition:beta:canonical_facts"),
                ]
            );
            assert_eq!(plan.partition_decisions.len(), 2);
            assert!(
                plan.partition_decisions
                    .iter()
                    .all(|d| d.status == EarlyCutoffPartitionStatus::EarlyCutoffHit)
            );
        }
    }

    #[test]
    fn single_partition_semantic_edit_invalidates_only_its_downstream_subgraph() {
        let (nodes, edges) = sample_vault_graph();
        let partitions = vec![
            PartitionFactDigest::new(
                id("partition:alpha:canonical_facts"),
                digest(0x11),
                digest(0x99),
            ),
            PartitionFactDigest::new(
                id("partition:beta:canonical_facts"),
                digest(0x22),
                digest(0x22),
            ),
        ];

        let plan = plan_fact_set_early_cutoff(&nodes, &edges, &partitions);
        assert!(plan.is_ok());
        if let Ok(plan) = plan {
            assert!(!plan.early_cutoff_hit);
            assert_eq!(
                plan.early_cutoff_partitions,
                vec![id("partition:beta:canonical_facts")]
            );
            assert_eq!(
                plan.invalidated_partitions,
                vec![id("partition:alpha:canonical_facts")]
            );

            let affected: Vec<neural_stream_memory_ir_contracts_core::ArtifactId> =
                plan.steps.iter().map(|s| s.artifact_id.clone()).collect();
            assert_eq!(
                affected,
                vec![
                    id("partition:alpha:datalog_beliefs"),
                    id("partition:alpha:recall_index"),
                    id("partition:alpha:reconcile_hypotheses"),
                    id("shared:global_summary"),
                ]
            );
            // Partition beta's downstream nodes must remain completely untouched
            assert!(!affected.contains(&id("partition:beta:datalog_beliefs")));
            assert!(!affected.contains(&id("partition:beta:reconcile_hypotheses")));
            assert!(!affected.contains(&id("partition:beta:recall_index")));
        }
    }

    #[test]
    fn multi_partition_invalidation_is_deterministic_across_input_orders() {
        let (nodes, edges) = sample_vault_graph();
        let alpha_changed = PartitionFactDigest::new(
            id("partition:alpha:canonical_facts"),
            digest(0x11),
            digest(0xaa),
        );
        let beta_changed = PartitionFactDigest::new(
            id("partition:beta:canonical_facts"),
            digest(0x22),
            digest(0xbb),
        );

        let plan_ab = plan_fact_set_early_cutoff(
            &nodes,
            &edges,
            &[alpha_changed.clone(), beta_changed.clone()],
        );
        let plan_ba = plan_fact_set_early_cutoff(&nodes, &edges, &[beta_changed, alpha_changed]);
        assert_eq!(plan_ab, plan_ba);

        if let Ok(plan) = plan_ab {
            assert!(!plan.early_cutoff_hit);
            assert!(plan.early_cutoff_partitions.is_empty());
            assert_eq!(plan.invalidated_partitions.len(), 2);

            // shared:global_summary receives both Supports (Taint) from alpha and DerivedFrom
            // (Disable) from beta; merged outcome must deterministically escalate to Disable
            // with both triggers sorted.
            let summary_step = plan
                .steps
                .iter()
                .find(|s| s.artifact_id == id("shared:global_summary"));
            assert!(summary_step.is_some());
            if let Some(step) = summary_step {
                assert_eq!(step.distance, 3);
                assert_eq!(step.outcome, crate::graph::InvalidationOutcome::Disable);
                assert_eq!(step.triggers.len(), 2);
                assert_eq!(step.triggers[0].from, id("partition:alpha:reconcile_hypotheses"));
                assert_eq!(step.triggers[1].from, id("partition:beta:reconcile_hypotheses"));
            }
        }
    }

    #[test]
    fn rejects_unknown_or_duplicate_partition_roots() {
        let (nodes, edges) = sample_vault_graph();
        let unknown = vec![PartitionFactDigest::new(
            id("partition:missing"),
            digest(0x01),
            digest(0x01),
        )];
        assert_eq!(
            plan_fact_set_early_cutoff(&nodes, &edges, &unknown),
            Err(crate::GraphError::UnknownRetractionRoot {
                artifact_id: id("partition:missing"),
            })
        );

        let dup = vec![
            PartitionFactDigest::new(
                id("partition:alpha:canonical_facts"),
                digest(0x01),
                digest(0x01),
            ),
            PartitionFactDigest::new(
                id("partition:alpha:canonical_facts"),
                digest(0x01),
                digest(0x02),
            ),
        ];
        assert_eq!(
            plan_fact_set_early_cutoff(&nodes, &edges, &dup),
            Err(crate::GraphError::DuplicateNode {
                artifact_id: id("partition:alpha:canonical_facts"),
            })
        );
    }
}
