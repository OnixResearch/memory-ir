/// Start a quiescence session for an existing immutable manifest.
///
/// This also permits voluntary disablement without a taint assertion. No
/// effect is authorized until fresh facts pass `authorize` for its command.
// r[impl parametric_memory.boundary]
pub fn begin(
    manifest: &super::super::AdapterManifest,
    request: super::Request,
) -> Result<super::Session, super::Error> {
    let identities = [
        request.identity,
        request.snapshot.epoch,
        request.snapshot.identity,
        request.snapshot.policy,
        request.cohort,
        request.resources,
        request.budget,
    ];
    if identities
        .iter()
        .any(|identity| identity.digest_bytes() == [0; 32])
    {
        return Err(super::Error::InvalidRequest);
    }
    let scope = super::Scope {
        request,
        manifest: manifest.bindings().identity,
        fallback: manifest.bindings().fallback,
    };
    debug_assert_ne!(scope.manifest.digest_bytes(), [0; 32]);
    debug_assert_ne!(scope.fallback.identity.digest_bytes(), [0; 32]);
    Ok(super::Session {
        scope,
        observations: alloc::vec::Vec::new(),
    })
}

/// Admit exactly the next step using current, complete external facts.
// r[impl parametric_memory.boundary]
pub fn authorize(
    session: &super::Session,
    facts: super::AuthorityFacts,
) -> Result<super::AuthorizedDispatch, super::Error> {
    let command = session.command().ok_or(super::Error::Complete)?;
    if !facts.allowed || facts.command != command || facts.decision.digest_bytes() == [0; 32] {
        return Err(super::Error::AuthorityDenied);
    }
    if facts.snapshot != command.scope.request.snapshot {
        return Err(super::Error::SnapshotDrift);
    }
    if facts.observed_at > facts.current_time || facts.current_time >= facts.valid_until {
        return Err(super::Error::AuthorityTime);
    }
    debug_assert!(facts.observed_at < facts.valid_until);
    debug_assert!(!session.is_complete());
    Ok(super::AuthorizedDispatch {
        command,
        decision: facts.decision,
        valid_until: facts.valid_until,
    })
}

/// Advance only after the shell obtains an exact, safe effect observation.
// r[impl parametric_memory.fallback]
pub fn observe(
    session: &super::Session,
    permit: super::AuthorizedDispatch,
    observation: super::Observation,
) -> Result<super::Session, super::Error> {
    let command = session.command().ok_or(super::Error::Complete)?;
    let is_bound = command == permit.command()
        && observation.command == command
        && observation.decision == permit.decision();
    let is_receipt_valid = observation.receipt.digest_bytes() != [0; 32]
        && !session
            .observations
            .iter()
            .any(|item| item.receipt == observation.receipt);
    let is_result_valid = match (command.step, observation.result) {
        (super::Step::FenceRoutes, super::EffectResult::RoutesFenced)
        | (super::Step::DisableAdapter, super::EffectResult::AdapterDisabled { remaining: 0 }) => {
            true
        }
        (
            super::Step::ObserveFallback,
            super::EffectResult::FallbackObserved {
                identity,
                adapter_omitted: true,
            },
        ) => identity == command.scope.fallback.identity,
        _ => false,
    };
    if !is_bound || !is_receipt_valid || !is_result_valid {
        return Err(super::Error::ObservationMismatch);
    }
    let mut next = session.clone();
    next.observations.push(observation);
    debug_assert_eq!(
        next.observations.len(),
        session.observations.len().saturating_add(1)
    );
    debug_assert!(next.observations.len() <= 3);
    Ok(next)
}
