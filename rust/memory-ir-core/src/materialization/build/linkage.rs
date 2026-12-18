/// Exact retained records presented for execution authentication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordBinding {
    /// Complete canonical training request, not its caller-generated identifier.
    pub training: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Owner-validated native request identity.
    pub invocation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Owner-validated native observation identity.
    pub observation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete encoded native request bytes retained by the issuer.
    pub request_record: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete encoded native observation bytes retained by the issuer.
    pub observation_record: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Product identity meaning established by the external execution evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityKind {
    /// BLAKE3 of complete opaque product bytes, without tensor interpretation.
    OpaqueBytes,
    /// Native recursive archive identity, not an opaque-byte digest.
    NativeArchive,
    /// Identity of an output attestation rather than its described contents.
    Attestation,
    /// The issuer did not establish product identity meaning.
    Unknown,
}

/// Facts authenticated externally, not self-authenticating credentials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordEvidence {
    /// Exact retained records actually authenticated, never copied from a query.
    pub binding: RecordBinding,
    /// Actual product identity meaning covered by the execution witness.
    pub product_kind: IdentityKind,
    /// Independently verified execution/input facts and fresh read authority.
    pub context: super::Context,
}

/// Admit authenticated record linkage before the existing observation policy.
// r[impl parametric_memory.boundary]
// r[impl parametric_memory.reuse]
pub fn inspect_record(
    plan: &super::super::training::Plan,
    scope: super::Scope,
    presented: RecordBinding,
    evidence: RecordEvidence,
    observation: super::Observation,
) -> Result<super::Inspection, super::Error> {
    if presented != evidence.binding {
        return Err(super::Error::RecordMismatch);
    }
    if presented.training != plan.binding() || presented.invocation != scope.invocation {
        return Err(super::Error::RecordMismatch);
    }
    if presented.observation != observation.identity {
        return Err(super::Error::RecordMismatch);
    }
    if !super::model::present(presented.request_record)
        || !super::model::present(presented.observation_record)
    {
        return Err(super::Error::RecordMismatch);
    }
    if evidence.product_kind != IdentityKind::OpaqueBytes {
        return Err(super::Error::ProductIdentityKind);
    }
    debug_assert_eq!(presented, evidence.binding);
    debug_assert_eq!(presented.training, plan.binding());
    super::inspect(plan, scope, evidence.context, observation)
}
