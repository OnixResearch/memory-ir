/// Dependency relation used by invalidation planning.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum RelationKind {
    /// The target was derived from the source.
    DerivedFrom,
    /// The source supports the target.
    Supports,
    /// The source contradicts the target.
    Contradicts,
    /// The source supersedes the target.
    Supersedes,
}

/// Whether a dependency edge was explicit or inferred by a shell.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EdgeProvenance {
    /// The artifact declared the edge.
    Declared,
    /// A versioned shell rule inferred the edge.
    Inferred,
}

/// Directed dependency edge from a source to its dependent target.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DependencyEdge {
    /// Dependency source.
    pub source: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Dependent artifact.
    pub target: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Dependency meaning.
    pub relation: RelationKind,
    /// How the edge entered the graph.
    pub provenance: EdgeProvenance,
}

/// Dry-run action required after an upstream retraction.
///
/// Declaration order is increasing severity and is used when several paths
/// reach one artifact.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum InvalidationOutcome {
    /// Re-run semantic or temporal checks.
    Reevaluate,
    /// Prevent authoritative use until supporting evidence is reviewed.
    Taint,
    /// Prevent loading or execution until rebuilt or re-approved.
    Disable,
}

impl RelationKind {
    /// Return the fail-closed invalidation action for this relation.
    #[must_use]
    pub const fn invalidation_outcome(self) -> InvalidationOutcome {
        let value = self as u8;
        if value == Self::DerivedFrom as u8 {
            return InvalidationOutcome::Disable;
        }
        if value == Self::Supports as u8 {
            return InvalidationOutcome::Taint;
        }
        if value == Self::Contradicts as u8 {
            return InvalidationOutcome::Reevaluate;
        }
        if value == Self::Supersedes as u8 {
            return InvalidationOutcome::Reevaluate;
        }
        InvalidationOutcome::Disable
    }
}

/// One edge that caused an invalidation step.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct InvalidationTrigger {
    /// Immediate source that propagated the effect.
    pub from: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Relation that determined the effect.
    pub relation: RelationKind,
    /// Whether the edge was declared or inferred.
    pub provenance: EdgeProvenance,
}

/// One affected artifact in deterministic closure order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidationStep {
    /// Affected artifact identity.
    pub artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Nearest graph distance from the retracted root.
    pub distance: u32,
    /// Strongest required outcome across all paths.
    pub outcome: InvalidationOutcome,
    /// Sorted unique immediate triggers.
    pub triggers: alloc::vec::Vec<InvalidationTrigger>,
}

impl InvalidationStep {
    /// Create the first invalidation step for one artifact.
    #[must_use]
    pub fn with_trigger(
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
        outcome: InvalidationOutcome,
        trigger: InvalidationTrigger,
        distance: u32,
    ) -> Self {
        Self {
            artifact_id,
            distance,
            outcome,
            triggers: alloc::vec::Vec::from([trigger]),
        }
    }

    /// Merge one path into an existing step and report whether to revisit it.
    #[must_use]
    pub fn merge_trigger(
        mut self,
        outcome: InvalidationOutcome,
        trigger: InvalidationTrigger,
        distance: u32,
    ) -> (Self, bool) {
        let strongest = core::cmp::max(self.outcome, outcome);
        let nearest = core::cmp::min(self.distance, distance);
        let is_enqueued = strongest != self.outcome || nearest != self.distance;
        self.outcome = strongest;
        self.distance = nearest;
        if !self.triggers.contains(&trigger) {
            self.triggers.push(trigger);
            self.triggers.sort();
        }
        (self, is_enqueued)
    }
}

/// Pure dry-run invalidation plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidationPlan {
    /// Root selected by the caller for hypothetical retraction.
    pub retracted_artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Deterministic closure sorted by distance and identity.
    pub steps: alloc::vec::Vec<InvalidationStep>,
}
