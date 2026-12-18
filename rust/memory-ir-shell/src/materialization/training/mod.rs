//! Request preparation and authority-checked dispatch through injected ports.
//! No concrete native executor or evidence issuer is selected here.

mod codec;
/// Fresh admission before a single consumed-permit dispatch.
pub mod execution;
/// Owned bounded execution mechanics; native authentication remains external.
pub mod native;
mod wire;

pub use codec::{Projection, project, verify};

/// Failure before a planning result can be returned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Deterministic request or current-authority rejection.
    Domain(neural_stream_memory_ir_core::materialization::training::Error),
    /// The pinned canonical encoding or exact comparison failed.
    Projection,
    /// The readiness service failed. No training effect was dispatched.
    Readiness(super::PortFailure),
}

/// Current service, input, and authority observations for one exact request.
pub trait ReadinessPort {
    /// Authenticate the supplied scope and inspect current input/service admission.
    /// A model output or successful process exit is not a readiness observation.
    fn current_readiness(
        &mut self,
        request: &neural_stream_memory_ir_core::materialization::training::Request,
        binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::training::Readiness,
        super::PortFailure,
    >;
}

/// A canonical plan, without trained weights or a materialization receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Preparation {
    /// Complete request bytes from the reviewed canonical adapter.
    pub projection: Projection,
    /// Planning-time decision. Later effects still require current authority.
    pub plan: neural_stream_memory_ir_core::materialization::training::Plan,
}

/// Admit and identify the request before querying the supplied readiness port.
// r[impl parametric_memory.boundary]
pub fn prepare(
    port: &mut impl ReadinessPort,
    draft: neural_stream_memory_ir_core::materialization::training::Draft,
    policy: neural_stream_memory_ir_core::materialization::training::Policy,
) -> Result<Preparation, Error> {
    let request = neural_stream_memory_ir_core::materialization::training::admit(draft, policy)
        .map_err(Error::Domain)?;
    let projection = project(&request)?;
    let facts = port
        .current_readiness(&request, projection.binding)
        .map_err(Error::Readiness)?;
    let plan = neural_stream_memory_ir_core::materialization::training::plan(
        request,
        projection.binding,
        facts,
    )
    .map_err(Error::Domain)?;
    debug_assert_eq!(plan.binding(), projection.binding);
    debug_assert_eq!(
        plan.status(),
        neural_stream_memory_ir_core::materialization::AdapterStatus::Planned
    );
    Ok(Preparation { projection, plan })
}
