/// Observed inference output reference. Adapter output remains advisory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Exact consumed permit including its distinct target.
    pub permit: super::Permit,
    /// Bound observed effect receipt.
    pub receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete output retained outside the core, not a VerifiedClaim.
    pub candidate: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit time of effect admission, before execution.
    pub admitted_at: i64,
}

/// Accept only an exactly bound observation admitted before exclusive expiry.
// r[impl parametric_memory.receipt]
pub fn observe(
    permit: super::Permit,
    observed: Observation,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Reason> {
    if observed.permit != permit
        || observed.admitted_at < permit.not_before()
        || observed.admitted_at >= permit.valid_until()
    {
        return Err(super::Reason::ObservationMismatch);
    }
    super::super::admission::required(observed.receipt, "receipt")
        .map_err(|_| super::Reason::ObservationMismatch)?;
    super::super::admission::required(observed.candidate, "candidate")
        .map_err(|_| super::Reason::ObservationMismatch)?;
    Ok(observed.candidate)
}
