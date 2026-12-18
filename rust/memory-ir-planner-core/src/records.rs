/// Deterministic graph and invalidation-plan rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GraphError {
    /// Graph contained the same node identity twice.
    DuplicateNode {
        /// Duplicate node identity.
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    },
    /// Retraction root was absent from the graph.
    UnknownRetractionRoot {
        /// Unknown identity.
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    },
    /// Edge named an identity absent from the graph.
    UnknownEdgeEndpoint {
        /// Unknown identity.
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    },
    /// Graph contained the same edge twice.
    DuplicateEdge {
        /// Duplicate edge.
        edge: crate::graph::DependencyEdge,
    },
    /// A declared graph or planning resource limit was exceeded.
    GraphLimitExceeded {
        /// Bounded resource class.
        resource: &'static str,
        /// Maximum accepted item count.
        limit: neural_stream_memory_ir_contracts_core::ItemCount,
        /// Rejected observed item count.
        observed: neural_stream_memory_ir_contracts_core::ItemCount,
    },
    /// The host index width could not be represented in receipt fields.
    CountWidthUnsupported {
        /// Bounded resource class.
        resource: &'static str,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct LocalItemCount(usize);

impl LocalItemCount {
    pub(crate) const fn new(value: usize) -> Self {
        Self(value)
    }

    pub(crate) const fn get(self) -> usize {
        self.0
    }
}

pub(crate) struct InvalidationLimits {
    pub(crate) affected_count: usize,
    pub(crate) queue_count: usize,
}

pub(crate) struct CountLimit {
    pub(crate) resource: &'static str,
    pub(crate) observed: LocalItemCount,
    pub(crate) limit: LocalItemCount,
    pub(crate) error_limit: neural_stream_memory_ir_contracts_core::ItemCount,
}

pub(crate) struct LimitErrorFacts {
    pub(crate) resource: &'static str,
    pub(crate) limit: LocalItemCount,
    pub(crate) observed: LocalItemCount,
}

pub(crate) struct PropagationState {
    pub(crate) queue: alloc::vec::Vec<(neural_stream_memory_ir_contracts_core::ArtifactId, u32)>,
    pub(crate) cursor: usize,
    pub(crate) affected: alloc::collections::BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
}

pub(crate) struct SourcePropagation<'a> {
    pub(crate) edges: &'a [crate::graph::DependencyEdge],
    pub(crate) retracted: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(crate) limits: &'a InvalidationLimits,
    pub(crate) state: PropagationState,
    pub(crate) source: neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(crate) next_distance: u32,
}

pub(crate) struct EdgeInput<'a> {
    pub(crate) affected: alloc::collections::BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
    pub(crate) edge: &'a crate::graph::DependencyEdge,
    pub(crate) next_distance: u32,
    pub(crate) max_affected_count: usize,
}

pub(crate) struct EdgeApplication {
    pub(crate) affected: alloc::collections::BTreeMap<
        neural_stream_memory_ir_contracts_core::ArtifactId,
        crate::graph::InvalidationStep,
    >,
    pub(crate) next: Option<(neural_stream_memory_ir_contracts_core::ArtifactId, u32)>,
}

pub(crate) fn validate_input_limit(input: CountLimit) -> Result<(), crate::GraphError> {
    if input.observed.get() > input.limit.get() {
        return Err(crate::GraphError::GraphLimitExceeded {
            resource: input.resource,
            limit: input.error_limit,
            observed: item_count(input.resource, input.observed)?,
        });
    }
    Ok(())
}

pub(crate) fn make_limit_error(
    facts: LimitErrorFacts,
) -> Result<crate::GraphError, crate::GraphError> {
    Ok(crate::GraphError::GraphLimitExceeded {
        resource: facts.resource,
        limit: item_count(facts.resource, facts.limit)?,
        observed: item_count(facts.resource, facts.observed)?,
    })
}

fn item_count(
    resource: &'static str,
    value: LocalItemCount,
) -> Result<neural_stream_memory_ir_contracts_core::ItemCount, crate::GraphError> {
    u64::try_from(value.get())
        .map(neural_stream_memory_ir_contracts_core::ItemCount::from_items)
        .map_err(|_| crate::GraphError::CountWidthUnsupported { resource })
}
