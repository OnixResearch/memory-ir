//! Pure read-epoch source currency and precise dependent-closure planning.

#[path = "invalidation/generated.rs"]
mod generated;
#[path = "invalidation/retention.rs"]
pub mod retention;
#[path = "invalidation/validation.rs"]
mod validation;
#[path = "invalidation/witness.rs"]
mod witness;
pub use generated::require_generated_lineage;

/// One artifact version in a complete immutable repository graph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Version {
    /// Stable artifact identity.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Immutable canonical content identity.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Status in this particular epoch, not at the source's original epoch.
    pub status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Role that determines whether incoming verified lineage is mandatory.
    pub kind: VersionKind,
}

/// Repository version role; a cache is a dependent, never source authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionKind {
    /// Independently admitted immutable raw source.
    Source,
    /// Published derived candidate with an immutable manifest.
    Candidate,
    /// Cached derived projection with a witnessed dependency.
    Cache,
}

/// Complete bounded graph observed for a particular read epoch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Exact read epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// All versions, including retained predecessors.
    pub versions: alloc::vec::Vec<Version>,
    /// Directed repository dependency and supersession edges.
    pub edges: alloc::vec::Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
    /// Verified candidate and cached-projection manifest edges not necessarily
    /// persisted in the repository's ordinary dependency graph.
    pub lineages: alloc::vec::Vec<Lineage>,
    /// Independent complete child manifests for every known derived version.
    pub witnesses: alloc::vec::Vec<Witness>,
    /// Actual model-input edges, kept distinct from complete raw-source edges.
    pub generated_lineages: alloc::vec::Vec<Lineage>,
    /// Complete ordered two-child input manifests for generated candidates.
    pub generated_witnesses: alloc::vec::Vec<Witness>,
}

/// Complete direct children witnessed from canonical candidate bytes or a
/// content-bound cache inventory; an edge list alone cannot prove completeness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Witness {
    /// Derived artifact or cache whose children are bound.
    pub dependent: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Complete ordered direct child artifacts.
    pub children: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
}

/// One verified child-to-derived-artifact relationship.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lineage {
    /// Original source or derived child.
    pub child: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Candidate or cached projection directly derived from that child.
    pub dependent: neural_stream_memory_ir_contracts_core::ArtifactId,
}

/// A source bound to the stored candidate, never identified by summary text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundSource {
    /// Stable artifact identity of the original raw source.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact original content identity.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Fail-closed graph or source-currency rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// The adapter did not supply the requested epoch or complete graph.
    Epoch,
    /// Missing, duplicate, malformed, or inconsistent graph or bound-source facts.
    Graph,
    /// Source has been replaced, retracted, or superseded at the read epoch.
    Stale,
}

/// Validate complete graph facts, including both edge endpoints, using the
/// accepted bounded dependent-closure planner rather than another graph rule.
pub fn validate(
    snapshot: &Snapshot,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Error> {
    if snapshot.epoch != epoch || epoch.content_identity().digest_bytes() == [0; 32] {
        return Err(Error::Epoch);
    }
    debug_assert_eq!(snapshot.epoch, epoch);
    let is_invalid_node_count = snapshot.versions.is_empty() || snapshot.versions.len() > 4_096;
    let is_invalid_edge_count = snapshot
        .edges
        .len()
        .saturating_add(snapshot.lineages.len())
        .saturating_add(snapshot.generated_lineages.len())
        > 16_384;
    let is_invalid_witness_count = snapshot
        .witnesses
        .len()
        .saturating_add(snapshot.generated_witnesses.len())
        > 4_096;
    if is_invalid_node_count || is_invalid_edge_count || is_invalid_witness_count {
        return Err(Error::Graph);
    }
    debug_assert!(snapshot.versions.len() <= 4_096);
    validation::check_membership(snapshot)
}

/// Match every direct source edge against the verified canonical candidate's
/// ordered original page, not an adapter's unsupported "complete" assertion.
pub fn require_candidate_lineage(
    snapshot: &Snapshot,
    candidate: &neural_stream_memory_ir_contracts_core::ArtifactId,
    sources: &[BoundSource],
) -> Result<(), Error> {
    validate(snapshot, snapshot.epoch)?;
    if sources.is_empty()
        || !snapshot
            .versions
            .iter()
            .any(|version| version.artifact == *candidate && version.kind == VersionKind::Candidate)
    {
        return Err(Error::Graph);
    }
    let declared_count = snapshot
        .lineages
        .iter()
        .filter(|edge| edge.dependent == *candidate)
        .count();
    let witness = snapshot
        .witnesses
        .iter()
        .find(|witness| witness.dependent == *candidate)
        .ok_or(Error::Graph)?;
    if declared_count != sources.len() || witness.children.len() != sources.len() {
        return Err(Error::Graph);
    }
    let is_wrong_child_order = witness
        .children
        .iter()
        .zip(sources)
        .any(|(child, source)| child != &source.artifact);
    if is_wrong_child_order {
        return Err(Error::Graph);
    }
    let is_missing_source = sources.iter().any(|source| {
        !snapshot
            .lineages
            .iter()
            .any(|edge| edge.dependent == *candidate && edge.child == source.artifact)
            || !snapshot.versions.iter().any(|version| {
                version.artifact == source.artifact
                    && version.content == source.content
                    && version.kind == VersionKind::Source
            })
    });
    if is_missing_source {
        return Err(Error::Graph);
    }
    debug_assert_eq!(declared_count, witness.children.len());
    debug_assert!(witness.children.len() <= 64);
    Ok(())
}

/// Check every exact bound version before any cached or stored projection is exposed.
/// `Supersedes` runs successor → predecessor in repository graph semantics.
/// An empty source list, or one naming an artifact twice, is [`Error::Graph`].
pub fn require_current(
    snapshot: &Snapshot,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    sources: &[BoundSource],
) -> Result<(), Error> {
    validate(snapshot, epoch)?;
    let mut artifacts = alloc::collections::BTreeSet::new();
    if sources.is_empty()
        || !sources
            .iter()
            .all(|source| artifacts.insert(&source.artifact))
    {
        return Err(Error::Graph);
    }
    for source in sources {
        let version = snapshot
            .versions
            .iter()
            .find(|row| row.artifact == source.artifact)
            .ok_or(Error::Graph)?;
        if version.content != source.content
            || !matches!(
                version.status,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
                    | neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
            )
            || snapshot.edges.iter().any(|edge| {
                edge.relation == neural_stream_memory_ir_planner_core::RelationKind::Supersedes
                    && edge.target == source.artifact
            })
        {
            return Err(Error::Stale);
        }
        debug_assert_eq!(version.content, source.content);
        debug_assert!(matches!(
            version.status,
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
                | neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
        ));
    }
    Ok(())
}

/// Plan exactly the changed artifact's dependents. Unrelated sibling branches
/// do not enter this closure merely because they share an ancestor.
pub fn affected(
    snapshot: &Snapshot,
    changed: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<neural_stream_memory_ir_planner_core::InvalidationPlan, Error> {
    validate(snapshot, snapshot.epoch)?;
    let nodes: alloc::vec::Vec<_> = snapshot
        .versions
        .iter()
        .map(|v| v.artifact.clone())
        .collect();
    debug_assert!(nodes.len() <= 4_096);
    let mut edges = alloc::vec::Vec::with_capacity(
        snapshot
            .edges
            .len()
            .saturating_add(snapshot.lineages.len())
            .saturating_add(snapshot.generated_lineages.len()),
    );
    // Each channel was checked for internal duplicates by `validate`. Only
    // identical inferred dependencies repeated across channels collapse here.
    let mut seen_inferred = alloc::collections::BTreeSet::new();
    for edge in &snapshot.edges {
        if edge.relation == neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
            && edge.provenance == neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred
        {
            seen_inferred.insert((&edge.source, &edge.target));
        }
        edges.push(edge.clone());
    }
    for lineage in snapshot.lineages.iter().chain(&snapshot.generated_lineages) {
        if seen_inferred.insert((&lineage.child, &lineage.dependent)) {
            edges.push(neural_stream_memory_ir_planner_core::DependencyEdge {
                source: lineage.child.clone(),
                target: lineage.dependent.clone(),
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred,
            });
        }
    }
    debug_assert!(edges.len() <= 16_384);
    // The accepted planner excludes its root from steps. The caller must
    // disable or re-evaluate `changed` itself and every returned dependent.
    neural_stream_memory_ir_planner_core::plan_invalidation(&nodes, &edges, changed)
        .map_err(|_| Error::Graph)
}
