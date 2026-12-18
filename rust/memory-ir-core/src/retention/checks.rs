//! Structural validation and explicit authorization gates.
//!
//! Every helper returns a denial instead of reading a clock, inferring
//! authority, or substituting a default for a missing observation.

/// Reject malformed, duplicated, or unbounded input before any policy gate.
pub(super) fn validate(request: &super::model::Request) -> Result<(), super::issue::Error> {
    validate_policy(request.policy)?;
    enforce_bounds(request)?;
    reject_absent_identities(request)?;
    reject_duplicate_holds(request)?;
    reject_duplicate_locations(request)?;
    reject_duplicate_derivatives(request)?;
    reject_duplicate_dependents(request)?;
    validate_required_copies(request)?;
    if let Some(authority) = request.authority {
        validate_authority(authority)?;
    }
    if let Some(release) = request.release {
        return validate_authority(release.authority);
    }
    Ok(())
}

/// Reject a hold, release, derivative, rebuild, approval, detector, or lineage
/// identity that is the all-zero absent identity.
///
/// Each one is either recorded in a plan or decides whether a purge may run:
/// an approval named by the absent identity would record no approved
/// remediation, yet waive a dependent that blocks the purge, and a rebuild
/// named by it would observe no rebuild, yet unblock the purge. A detector
/// named by it observed nothing, yet would turn a retained payload into a
/// lossy redaction.
fn reject_absent_identities(request: &super::model::Request) -> Result<(), super::issue::Error> {
    let is_hold_absent = request
        .holds
        .iter()
        .any(|hold| is_unbound(hold.hold_identity))
        || request
            .release
            .is_some_and(|release| is_unbound(release.hold_identity));
    let is_derivative_absent = request.derivatives.iter().any(|derivative| {
        is_unbound(derivative.derivative_identity)
            || matches!(
                derivative.state,
                super::locations::DerivativeState::Rebuilt { rebuild_identity }
                    if is_unbound(rebuild_identity)
            )
    });
    let is_approval_absent = request.dependents.iter().any(|dependent| {
        matches!(
            dependent.state,
            super::locations::DependentState::ApprovedUnresolved { approval }
                if is_unbound(approval)
        )
    });
    let is_lineage_absent = request.lineage_identity.is_some_and(is_unbound);
    let is_detector_absent = matches!(
        request.sensitivity,
        super::model::SensitivityClass::SecretDetected { detector } if is_unbound(detector)
    );
    if is_hold_absent
        || is_derivative_absent
        || is_approval_absent
        || is_lineage_absent
        || is_detector_absent
    {
        return Err(super::issue::Error::MissingIdentity);
    }
    Ok(())
}

fn validate_required_copies(request: &super::model::Request) -> Result<(), super::issue::Error> {
    if request.required_copies.is_empty()
        || request.required_copies.len() > usize::from(request.policy.max_locations)
    {
        return Err(super::issue::Error::InvalidInventory);
    }
    if !request.required_copies.contains(&request.content_identity) {
        return Err(super::issue::Error::InvalidInventory);
    }
    for (index, identity) in request.required_copies.iter().enumerate() {
        if identity.digest_bytes() == [0; 32] || request.required_copies[..index].contains(identity)
        {
            return Err(super::issue::Error::InvalidInventory);
        }
    }
    for location in &request.locations {
        if location.location_identity.digest_bytes() == [0; 32]
            || location.content_identity.digest_bytes() == [0; 32]
            || !request.required_copies.contains(&location.content_identity)
        {
            return Err(super::issue::Error::InvalidInventory);
        }
    }
    debug_assert!(request.required_copies.len() <= usize::from(request.policy.max_locations));
    debug_assert!(request.required_copies.contains(&request.content_identity));
    Ok(())
}

/// An observed listed entry is not evidence that *all* relevant locations
/// were listed; a whole-payload purge also needs the source's primary copy.
pub(super) fn inventory_complete(request: &super::model::Request) -> bool {
    request.inventory_complete
        && request.locations.iter().all(|location| location.observed)
        && request.required_copies.iter().all(|identity| {
            request
                .locations
                .iter()
                .any(|location| location.content_identity == *identity && location.observed)
        })
        && request.locations.iter().any(|location| {
            location.content_identity == request.content_identity
                && location.class == super::locations::LocationClass::Primary
                && location.observed
        })
}

/// Reject a reviewed policy whose bounds cannot bound anything.
pub(super) fn validate_policy(policy: super::model::Policy) -> Result<(), super::issue::Error> {
    // The all-zero digest is the "no reviewed policy" sentinel; every plan
    // records this identity as the policy that required its effect.
    if policy.policy_identity.digest_bytes() == [0; 32] {
        return Err(super::issue::Error::InvalidPolicy);
    }
    let bounds = [
        policy.max_locations,
        policy.max_dependents,
        policy.max_derivatives,
        policy.max_holds,
    ];
    if bounds.contains(&0) {
        return Err(super::issue::Error::InvalidPolicy);
    }
    debug_assert!(!bounds.is_empty());
    debug_assert!(policy.max_locations > 0);
    Ok(())
}

/// Reject an authority observation whose validity window runs backward.
pub(super) fn validate_authority(
    authority: super::model::AuthorityFacts,
) -> Result<(), super::issue::Error> {
    if authority.observed_at > authority.valid_until {
        return Err(super::issue::Error::InvalidAuthorityWindow);
    }
    debug_assert!(authority.observed_at <= authority.valid_until);
    Ok(())
}

fn enforce_bounds(request: &super::model::Request) -> Result<(), super::issue::Error> {
    let policy = request.policy;
    let counts = [
        ("locations", request.locations.len(), policy.max_locations),
        (
            "dependents",
            request.dependents.len(),
            policy.max_dependents,
        ),
        (
            "derivatives",
            request.derivatives.len(),
            policy.max_derivatives,
        ),
        ("holds", request.holds.len(), policy.max_holds),
    ];
    for (resource, observed, limit) in counts {
        if observed > usize::from(limit) {
            return Err(super::issue::Error::LimitExceeded(resource));
        }
    }
    debug_assert!(request.locations.len() <= usize::from(policy.max_locations));
    debug_assert!(request.dependents.len() <= usize::from(policy.max_dependents));
    Ok(())
}

fn reject_duplicate_holds(request: &super::model::Request) -> Result<(), super::issue::Error> {
    let mut seen = alloc::collections::BTreeSet::new();
    for hold in &request.holds {
        if !seen.insert(hold.hold_identity) {
            return Err(super::issue::Error::DuplicateEntry("holds"));
        }
    }
    Ok(())
}

fn reject_duplicate_locations(request: &super::model::Request) -> Result<(), super::issue::Error> {
    let mut seen = alloc::collections::BTreeSet::new();
    for location in &request.locations {
        if !seen.insert(location.location_identity) {
            return Err(super::issue::Error::DuplicateEntry("locations"));
        }
    }
    Ok(())
}

fn reject_duplicate_derivatives(
    request: &super::model::Request,
) -> Result<(), super::issue::Error> {
    let mut seen = alloc::collections::BTreeSet::new();
    for derivative in &request.derivatives {
        if !seen.insert(derivative.derivative_identity) {
            return Err(super::issue::Error::DuplicateEntry("derivatives"));
        }
    }
    Ok(())
}

/// One dependent has one observed invalidation state. Listed twice, it could
/// be both invalidated and pending, or approved twice under different
/// approvals.
fn reject_duplicate_dependents(request: &super::model::Request) -> Result<(), super::issue::Error> {
    let mut seen = alloc::collections::BTreeSet::new();
    for dependent in &request.dependents {
        if !seen.insert(&dependent.artifact_id) {
            return Err(super::issue::Error::DuplicateEntry("dependents"));
        }
    }
    Ok(())
}

/// Report whether any hold remains active after the requested release.
pub(super) fn has_active_hold(
    request: &super::model::Request,
    released: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> bool {
    request
        .holds
        .iter()
        .any(|hold| !released.contains(&hold.hold_identity))
}

/// Report whether the declared schedule expired at the supplied instant.
pub(super) fn is_expired(request: &super::model::Request, now: i64) -> bool {
    match request.schedule.expires_at {
        None => false,
        Some(expires_at) => now >= expires_at,
    }
}

/// Report whether the observed sensitivity class is a detected secret.
pub(super) fn is_secret(sensitivity: super::model::SensitivityClass) -> bool {
    matches!(
        sensitivity,
        super::model::SensitivityClass::SecretDetected { .. }
    )
}

/// Refuse a hold release that is not authorized for a currently active hold.
pub(super) fn release_denial(
    request: &super::model::Request,
    now: i64,
) -> Option<super::plans::Denial> {
    let release = request.release?;
    let is_active = request
        .holds
        .iter()
        .any(|hold| hold.hold_identity == release.hold_identity);
    if !is_active {
        return Some(super::plans::Denial::UnknownHold);
    }
    authority_denial(release.authority, now, release.authority.can_release_hold)
}

const fn authority_denial(
    authority: super::model::AuthorityFacts,
    now: i64,
    is_permitted: bool,
) -> Option<super::plans::Denial> {
    if now >= authority.valid_until {
        return Some(super::plans::Denial::AuthorityExpired);
    }
    // The all-zero digest is the repository-wide "no decision observed"
    // sentinel; it never authorizes a purge or a hold release.
    if now < authority.observed_at || is_unbound(authority.decision_identity) {
        return Some(super::plans::Denial::AuthorityDenied);
    }
    if is_permitted {
        return None;
    }
    Some(super::plans::Denial::AuthorityDenied)
}

/// Return whether an identity is the all-zero sentinel.
const fn is_unbound(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    let bytes = identity.digest_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != 0 {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

/// Return the current authority for a destructive purge, or the refusal.
pub(super) fn purge_authority(
    request: &super::model::Request,
    now: i64,
) -> Result<super::model::AuthorityFacts, super::plans::Denial> {
    let Some(authority) = request.authority else {
        return Err(super::plans::Denial::MissingAuthority);
    };
    match authority_denial(authority, now, authority.can_purge) {
        Some(denial) => Err(denial),
        None => Ok(authority),
    }
}

/// Report whether one dependent must be invalidated before any purge.
pub(super) fn is_dependent_blocking(
    state: super::locations::DependentState,
    allows_unresolved: bool,
) -> bool {
    if matches!(state, super::locations::DependentState::Pending) {
        return true;
    }
    if matches!(
        state,
        super::locations::DependentState::ApprovedUnresolved { .. }
    ) {
        return !allows_unresolved;
    }
    false
}

/// Report whether one derivative must be remediated before any purge.
pub(super) fn is_derivative_blocking(
    state: super::locations::DerivativeState,
    allows_unresolved: bool,
) -> bool {
    if matches!(state, super::locations::DerivativeState::RoutingActive) {
        return true;
    }
    if matches!(state, super::locations::DerivativeState::RoutingDisabled) {
        return !allows_unresolved;
    }
    false
}
