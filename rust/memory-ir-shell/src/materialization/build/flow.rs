/// Authenticated record inspection, not content evidence or a host capability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Checked {
    native_request: mantle_build_contract::BuildRequest,
    native_observation: mantle_build_contract::BuildObservation,
    binding: neural_stream_memory_ir_core::materialization::build::RecordBinding,
    inspection: neural_stream_memory_ir_core::materialization::build::Inspection,
}

impl Checked {
    /// Preserve every owner request field without allowing mutation.
    #[must_use]
    pub const fn native_request(&self) -> &mantle_build_contract::BuildRequest {
        &self.native_request
    }
    /// Preserve native logs, metrics, non-claims, receipts, and failure truth.
    #[must_use]
    pub const fn native_observation(&self) -> &mantle_build_contract::BuildObservation {
        &self.native_observation
    }
    /// Bind complete bytes separately from the owner's semantic identity.
    #[must_use]
    pub const fn binding(
        &self,
    ) -> neural_stream_memory_ir_core::materialization::build::RecordBinding {
        self.binding
    }
    /// Checked metadata only. No output was read and no tensor was interpreted.
    #[must_use]
    pub const fn inspection(
        &self,
    ) -> &neural_stream_memory_ir_core::materialization::build::Inspection {
        &self.inspection
    }
}

/// Decode and authenticate once, then apply deterministic admission.
///
/// The composition root must supply a trusted implementation of the evidence
/// port. This operation neither authenticates a caller-provided implementation
/// nor constructs execution evidence from the request. It performs no read of
/// product contents, execution, signing, retry, or promotion.
// r[impl parametric_memory.boundary]
pub fn inspect(
    port: &mut impl super::ExecutionEvidencePort,
    plan: &neural_stream_memory_ir_core::materialization::training::Plan,
    scope: neural_stream_memory_ir_core::materialization::build::Scope,
    input: super::Input<'_>,
) -> Result<Checked, super::Error> {
    let canonical = super::super::training::project(plan.request())
        .map_err(|_error| super::Error::TrainingBinding)?;
    if canonical.binding != plan.binding() || canonical.binding != scope.training {
        return Err(super::Error::TrainingBinding);
    }
    let decoded = super::codec::decode(input, scope)?;
    let observation = super::projection::observation(&decoded.observation)?;
    let evidence = port
        .authenticate(decoded.binding)
        .map_err(super::Error::Evidence)?;
    let inspection = neural_stream_memory_ir_core::materialization::build::inspect_record(
        plan,
        scope,
        decoded.binding,
        evidence,
        observation,
    )
    .map_err(super::Error::Domain)?;
    debug_assert_eq!(inspection.scope(), scope);
    debug_assert_eq!(
        inspection.observation().identity,
        decoded.binding.observation
    );
    Ok(Checked {
        native_request: decoded.request,
        native_observation: decoded.observation,
        binding: decoded.binding,
        inspection,
    })
}
