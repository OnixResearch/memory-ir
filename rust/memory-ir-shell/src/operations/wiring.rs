//! The visible deployment composition root.

/// Every adapter the root owns. Each stands in for one external owner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Adapters {
    /// Repository writer.
    pub writer: super::fakes::Writer,
    /// External key custodian and credential-fact source.
    pub custody: super::fakes::Custody,
    /// Revocation feed.
    pub feed: super::fakes::Feed,
    /// Traffic control plane.
    pub switchboard: super::fakes::Switchboard,
    /// Observability collector and evidence exporter.
    pub collector: super::fakes::Collector,
    /// Runbook console.
    pub console: super::fakes::Console,
    /// Writer fencing through the archived recovery contract.
    pub fencer: super::fakes::Fencer,
    /// Isolated restore through the archived recovery contract.
    pub restorer: super::fakes::Restorer,
    /// Operator receipt ledger.
    pub ledger: super::fakes::Ledger,
}

/// A refused startup, returning the untouched adapters as evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    /// Core composition error.
    pub error: neural_stream_memory_ir_core::operations::CompositionError,
    /// Adapters exactly as supplied; no port was called.
    pub adapters: Adapters,
}

/// An admitted deployment and the adapters it owns.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Root {
    deployment: neural_stream_memory_ir_core::operations::Deployment,
    /// Owned adapters.
    pub adapters: Adapters,
}

impl Root {
    /// Return the admitted deployment.
    #[must_use]
    pub const fn deployment(&self) -> &neural_stream_memory_ir_core::operations::Deployment {
        &self.deployment
    }
}

// r[impl memory_operations.composition]
// r[impl memory_operations.ports]
/// Admit the declared deployment before any adapter is used.
///
/// # Errors
///
/// Returns the refusal and the untouched adapters when the core rejects the
/// selection, so no repository operation can have happened.
pub fn compose(
    selection: &neural_stream_memory_ir_core::operations::Selection,
    adapters: Adapters,
) -> Result<Root, Box<Refusal>> {
    let writer_operation_count = adapters.writer.operation_count;
    match neural_stream_memory_ir_core::operations::compose(selection) {
        Ok(deployment) => {
            debug_assert_eq!(deployment.bindings().len(), 16);
            Ok(Root {
                deployment,
                adapters,
            })
        }
        Err(error) => {
            debug_assert_eq!(adapters.writer.operation_count, writer_operation_count);
            Err(Box::new(Refusal { error, adapters }))
        }
    }
}
