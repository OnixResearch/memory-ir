/// One freshly admitted read batch, not a persistent capability or tensor permit.
/// The trusted host must recheck revocation and time at its effect boundary.
#[derive(Debug, Eq, PartialEq)]
pub struct ReadPermit {
    inspection: super::Inspection,
    probe_ceilings: [u64; 2],
}

impl ReadPermit {
    /// Exact products, scope and current authority for the trusted read host.
    #[must_use]
    pub const fn inspection(&self) -> &super::Inspection {
        &self.inspection
    }

    /// Maximum accepted tensor and transcript payload sizes, in role order.
    #[must_use]
    pub const fn ceilings(&self) -> [u64; 2] {
        let limits = self.inspection.limits();
        [limits.tensor_bytes, limits.log_bytes]
    }

    /// Bounded acquisition allowance, including one EOF-detection byte per role.
    /// The extra byte is never an accepted payload or an increased tensor limit.
    #[must_use]
    pub const fn probe_ceilings(&self) -> [u64; 2] {
        self.probe_ceilings
    }
}

/// Recheck a prior inspection against fresh facts before a content effect.
// r[impl parametric_memory.boundary]
pub fn authorize_read(
    plan: &super::super::training::Plan,
    inspection: &super::Inspection,
    current: super::Context,
) -> Result<ReadPermit, super::Error> {
    let witness = super::check_context(plan, inspection.scope(), current)?;
    if witness != inspection.witness || current.authority.decision != inspection.authority.decision
    {
        return Err(super::Error::ContextChanged);
    }
    if current.authority.valid_until != inspection.authority.valid_until
        || current.authority.now < inspection.authority.now
    {
        return Err(super::Error::ContextChanged);
    }
    if inspection.observation().outcome != super::Outcome::Success {
        return Err(super::Error::NotSuccessful);
    }
    debug_assert_eq!(inspection.observation().products.len(), 2);
    debug_assert_eq!(witness.scope, current.authority.scope);
    let limits = inspection.limits();
    let probe_ceilings = [
        limits
            .tensor_bytes
            .checked_add(1)
            .ok_or(super::Error::ResourceLimit)?,
        limits
            .log_bytes
            .checked_add(1)
            .ok_or(super::Error::ResourceLimit)?,
    ];
    Ok(ReadPermit {
        probe_ceilings,
        inspection: super::Inspection {
            witness,
            authority: current.authority,
            observation: inspection.observation().clone(),
        },
    })
}

/// Check payload lengths before the shell hashes or exposes returned buffers.
// r[impl parametric_memory.boundary]
pub fn check_read_sizes(permit: &ReadPermit, lengths: [u64; 2]) -> Result<(), super::Error> {
    if lengths
        .into_iter()
        .zip(permit.ceilings())
        .any(|(bytes, limit)| bytes == 0 || bytes > limit)
    {
        return Err(super::Error::ResourceLimit);
    }
    debug_assert!(lengths.into_iter().all(|bytes| bytes > 0));
    Ok(())
}

/// Clock failures at an individual protected I/O checkpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadTimeError {
    /// The supplied clock precedes the fresh read grant.
    BeforeGrant,
    /// The exclusive read deadline has been reached.
    Expired,
}

/// Validate an effect checkpoint supplied by the trusted access lease.
// r[impl parametric_memory.boundary]
pub fn check_read_time(permit: &ReadPermit, now: i64) -> Result<(), ReadTimeError> {
    let authority = permit.inspection.authority();
    if now < authority.now {
        return Err(ReadTimeError::BeforeGrant);
    }
    if now >= authority.valid_until {
        return Err(ReadTimeError::Expired);
    }
    debug_assert!(now >= authority.now);
    debug_assert!(now < authority.valid_until);
    Ok(())
}

/// Consume the admitted batch and enforce its fresh lower time bound after I/O.
// r[impl parametric_memory.receipt]
pub fn finish_read(
    plan: &super::super::training::Plan,
    permit: ReadPermit,
    current: super::Context,
    contents: super::Contents,
) -> Result<super::Evidence, super::Error> {
    super::accept_contents(plan, permit.inspection, current, contents)
}
