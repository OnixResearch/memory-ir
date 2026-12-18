/// Authenticated current readiness, obtained outside the core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Readiness {
    /// BLAKE3 identity of the complete canonical request checked by the service.
    pub request_binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current input admission, including every source and requested epoch.
    pub inputs_current: bool,
    /// Admitted trainer service, if supplied.
    pub trainer: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Admitted native materializer service, if supplied.
    pub materializer: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact externally enforced authority scope.
    pub authority_scope: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authenticated decision identity, not a claim from a model.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current permission to plan this exact job.
    pub allowed: bool,
    /// Authority observation time.
    pub observed_at: i64,
    /// Current time obtained by the shell.
    pub current_time: i64,
    /// Exclusive expiry, checked again before any later effect.
    pub valid_until: i64,
}

/// Planned work only. A later executor must obtain fresh effect authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    request: super::Request,
    binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
    readiness: Readiness,
}

impl Plan {
    /// Inspect the immutable, complete request.
    #[must_use]
    pub const fn request(&self) -> &super::Request {
        &self.request
    }

    /// Exact canonical request identity observed by the readiness service.
    #[must_use]
    pub const fn binding(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.binding
    }

    /// Planning-time facts. These are not a reusable execution grant.
    #[must_use]
    pub const fn readiness(&self) -> Readiness {
        self.readiness
    }

    /// Planning never implies training, verification, or promotion.
    #[must_use]
    pub const fn status(&self) -> super::super::AdapterStatus {
        super::super::AdapterStatus::Planned
    }
}

/// Validate current service and authority facts for an exact canonical request.
/// The shell supplies `binding` only after projecting this same request.
// r[impl parametric_memory.reuse]
// r[impl parametric_memory.boundary]
pub fn plan(
    request: super::Request,
    binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
    facts: Readiness,
) -> Result<Plan, super::Error> {
    if binding.digest_bytes() == [0; 32]
        || facts.request_binding != binding
        || !facts.inputs_current
    {
        return Err(super::Error::StaleInputs);
    }
    let required = request.bindings().services;
    validate_service(facts.trainer, required.trainer, super::Service::Trainer)?;
    validate_service(
        facts.materializer,
        required.materializer,
        super::Service::Materializer,
    )?;
    if !facts.allowed
        || facts.authority_scope != required.authority_scope
        || facts.authority_decision.digest_bytes() == [0; 32]
    {
        return Err(super::Error::AuthorityDenied);
    }
    if facts.observed_at > facts.current_time || facts.current_time >= facts.valid_until {
        return Err(super::Error::AuthorityTime);
    }
    debug_assert!(facts.observed_at < facts.valid_until);
    debug_assert!(facts.inputs_current);
    Ok(Plan {
        request,
        binding,
        readiness: facts,
    })
}

fn validate_service(
    supplied: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    required: neural_stream_memory_ir_contracts_core::ContentIdentity,
    role: super::Service,
) -> Result<(), super::Error> {
    let supplied = supplied.ok_or(super::Error::MissingCapability(role))?;
    if supplied != required {
        return Err(super::Error::ServiceMismatch(role));
    }
    Ok(())
}
