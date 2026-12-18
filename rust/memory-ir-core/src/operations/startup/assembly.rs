//! Structural checks behind deployment composition.

/// Return whether policy permits one trust entry at all.
///
/// Signing, promotion, and repository writes are reserved to their single
/// owning service; no model, repository, query, or deployment process holds
/// them by default.
#[must_use]
pub const fn is_permitted(trust: super::topology::Trust) -> bool {
    if matches!(trust.effect, super::topology::Effect::Sign) {
        return matches!(trust.service, super::topology::Service::Signer);
    }
    if matches!(trust.effect, super::topology::Effect::Promote) {
        return matches!(trust.service, super::topology::Service::Promoter);
    }
    if matches!(trust.effect, super::topology::Effect::Write) {
        return matches!(trust.service, super::topology::Service::Writer);
    }
    true
}

/// Return whether a profile binds exactly one fully bound repository writer.
pub(super) fn has_writer(profile: &super::topology::Profile) -> bool {
    let mut writers = profile
        .bindings
        .iter()
        .filter(|row| matches!(row.service, super::topology::Service::Writer));
    let Some(writer) = writers.next() else {
        return false;
    };
    writers.next().is_none() && is_bound(writer)
}

/// Return whether every identity and the host placement are bound.
pub(super) fn is_bound(binding: &super::topology::Binding) -> bool {
    let identities = binding.identities;
    let parts = [
        identities.binary,
        identities.configuration,
        identities.policy,
        identities.schema,
        identities.protocol,
        identities.repository,
        identities.model,
        identities.adapter,
        binding.host,
    ];
    parts.iter().all(|part| !super::super::is_unbound(*part))
}

/// Return whether the reviewed profile is complete, bound, and not over-trusted.
pub(super) fn is_reviewable(profile: &super::topology::Profile) -> bool {
    let services = super::topology::SERVICES;
    debug_assert_eq!(services.len(), 16);
    let is_complete = profile.bindings.len() == services.len()
        && services.iter().all(|service| {
            profile
                .bindings
                .iter()
                .filter(|row| row.service == *service && is_bound(row))
                .count()
                == 1
        });
    let is_trusted = profile.trust.iter().all(|row| is_permitted(*row));
    let is_linked = profile.links.iter().all(|row| row.source != row.target);
    is_complete && is_trusted && is_linked && !super::super::is_unbound(profile.authority_epoch)
}

/// Require exactly the reviewed binding for every service in canonical order.
pub(super) fn check_bindings(
    selection: &super::topology::Selection,
) -> Result<(), super::topology::CompositionError> {
    let services = super::topology::SERVICES;
    debug_assert!(is_reviewable(&selection.frozen));
    debug_assert!(!services.is_empty());
    for service in services {
        let admitted = selection
            .frozen
            .bindings
            .iter()
            .find(|row| row.service == service)
            .ok_or(super::topology::CompositionError::ProfileInvalid)?;
        let mut offered = selection
            .declared
            .bindings
            .iter()
            .filter(|row| row.service == service);
        let first = offered
            .next()
            .ok_or(super::topology::CompositionError::MissingService(service))?;
        if offered.next().is_some() {
            return Err(super::topology::CompositionError::DuplicateService(service));
        }
        if first != admitted {
            return Err(super::topology::CompositionError::UnadmittedBinding(
                service,
            ));
        }
    }
    Ok(())
}
