/// One complete product measured by the shell, not by the producer's claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeasuredProduct {
    /// Observed role.
    pub role: super::Role,
    /// BLAKE3 of complete returned bytes.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Store actually read by the content adapter.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Measured byte count.
    pub bytes: u64,
}

/// Bound batch content observation. The port must enforce the read ceilings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contents {
    /// Scope actually consumed by the read host.
    pub scope: super::Scope,
    /// Exact authority decision consumed at the read boundary.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Actual read admission time.
    pub admitted_at: i64,
    /// Tensor and transcript, in that order.
    pub products: [MeasuredProduct; 2],
}

/// Recheck current facts and accept complete contents, not tensor semantics.
// r[impl parametric_memory.receipt]
pub fn accept_contents(
    plan: &super::super::training::Plan,
    inspection: super::Inspection,
    current: super::Context,
    contents: Contents,
) -> Result<super::Evidence, super::Error> {
    let witness = super::check_context(plan, inspection.scope(), current)?;
    if witness != inspection.witness
        || current.authority.decision != inspection.authority.decision
        || current.authority.valid_until != inspection.authority.valid_until
    {
        return Err(super::Error::ContextChanged);
    }
    if contents.scope != inspection.scope()
        || contents.authority_decision != inspection.authority.decision
    {
        return Err(super::Error::ContextChanged);
    }
    if current.authority.now < inspection.authority.now
        || contents.admitted_at < inspection.authority.now
    {
        return Err(super::Error::ContextChanged);
    }
    if contents.admitted_at >= inspection.authority.valid_until
        || contents.admitted_at > current.authority.now
    {
        return Err(super::Error::ContextChanged);
    }
    if inspection.observation.outcome != super::Outcome::Success {
        return Err(super::Error::NotSuccessful);
    }
    let ceilings = [
        inspection.limits().tensor_bytes,
        inspection.limits().log_bytes,
    ];
    for ((observed, product), ceiling) in contents
        .products
        .iter()
        .zip(&inspection.observation.products)
        .zip(ceilings)
    {
        if observed.role != product.role
            || observed.store != product.store
            || observed.content != product.artifact
        {
            return Err(super::Error::ContentMismatch);
        }
        if observed.bytes == 0 || observed.bytes > ceiling {
            return Err(super::Error::ResourceLimit);
        }
    }
    debug_assert_eq!(
        inspection.observation.products.len(),
        contents.products.len()
    );
    debug_assert_eq!(inspection.scope(), contents.scope);
    Ok(super::Evidence {
        inspection,
        products: contents.products,
    })
}
