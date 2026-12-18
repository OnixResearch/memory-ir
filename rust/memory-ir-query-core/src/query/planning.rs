/// Validate explicit facts and return a pure epoch-bound plan.
///
/// Caller bounds must satisfy `page_items <= total_items`,
/// `total_items <= policy.max_total_items`, and
/// `policy.max_scan_items >= policy.max_total_items`. A declared total
/// therefore never narrows a page below `page_items`: it raises the adapter
/// window the policy must serve, while the page bound selects the records.
pub fn plan(
    request: super::model::Request,
    policy: super::model::Policy,
) -> Result<super::model::Plan, super::issue::Error> {
    validate_policy(&request, policy)?;
    validate_filters(&request, policy)?;
    validate_authority(&request, policy)?;
    validate_continuation(&request, policy)?;
    debug_assert_eq!(request.policy_identity, policy.identity);
    debug_assert_eq!(
        request.authority.principal_identity,
        request.principal_identity
    );
    Ok(super::model::Plan {
        repository_identity: request.repository_identity,
        epoch: request.epoch,
        principal_identity: request.principal_identity,
        authority_decision_identity: request.authority.decision_identity,
        filters: request.filters,
        bounds: request.bounds,
        policy_identity: request.policy_identity,
        ordering_identity: policy.ordering_identity,
        continuation: request.continuation,
        max_scan_items: policy.max_scan_items,
    })
}

/// Bind experience recall to the same query plan without authority expansion.
///
/// The proposal is admitted only when it cannot expand the authorized request
/// ([`super::Error::RecallExpansion`]) and names each field class at most once
/// ([`super::Error::InvalidFilters`]).
/// The returned plan is the request's plan: no filter identity is rewritten
/// here, so a proposal that is narrower than the request does not narrow the
/// plan. Callers that need fewer bytes must bind the narrower filter set, with
/// its own identity, before planning.
pub fn plan_recall(
    request: super::model::Request,
    proposal: &super::model::RecallProposal,
    policy: super::model::Policy,
) -> Result<super::model::Plan, super::issue::Error> {
    let is_episode_only = request.filters.families.as_slice()
        == [neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode];
    let is_scope_equal = proposal.scope == request.filters.scope;
    let is_sensitivity_narrow = proposal.sensitivity_ceiling <= request.filters.sensitivity_ceiling;
    let is_field_set_narrow = proposal
        .fields
        .iter()
        .all(|field| request.filters.fields.contains(field));
    if !is_episode_only || !is_scope_equal {
        return Err(super::issue::Error::RecallExpansion);
    }
    if !is_sensitivity_narrow || !is_field_set_narrow {
        return Err(super::issue::Error::RecallExpansion);
    }
    let mut proposed = alloc::collections::BTreeSet::new();
    if !proposal.fields.iter().all(|field| proposed.insert(*field)) {
        return Err(super::issue::Error::InvalidFilters);
    }
    debug_assert!(is_episode_only);
    debug_assert!(is_field_set_narrow);
    plan(request, policy)
}

pub(super) fn validate_policy(
    request: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    if request.policy_identity != policy.identity {
        return Err(super::issue::Error::PolicyIdentityMismatch);
    }
    let is_identity_valid = !is_zero(policy.identity) && !is_zero(policy.ordering_identity);
    let is_filter_bound_set_valid =
        policy.max_families > 0 && policy.max_statuses > 0 && policy.max_fields > 0;
    let is_scan_bound_set_valid = policy.max_authority_scopes > 0
        && policy.max_page_items > 0
        && policy.max_total_items > 0
        && policy.max_scan_items >= policy.max_total_items;
    if !is_identity_valid || !is_filter_bound_set_valid {
        return Err(super::issue::Error::InvalidPolicy);
    }
    if !is_scan_bound_set_valid {
        return Err(super::issue::Error::InvalidPolicy);
    }
    Ok(())
}

pub(super) fn validate_filters(
    request: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let is_identity_valid = !is_zero(request.repository_identity)
        && !is_zero(request.epoch.content_identity())
        && !is_zero(request.principal_identity)
        && !is_zero(request.filters.identity);
    if !is_identity_valid {
        return Err(super::issue::Error::MissingIdentity);
    }
    let is_page_bound_valid =
        request.bounds.page_items > 0 && request.bounds.page_items <= policy.max_page_items;
    let is_total_bound_valid =
        request.bounds.total_items > 0 && request.bounds.total_items <= policy.max_total_items;
    if !is_page_bound_valid || !is_total_bound_valid {
        return Err(super::issue::Error::InvalidBounds);
    }
    if u32::from(request.bounds.page_items) > request.bounds.total_items {
        return Err(super::issue::Error::InvalidBounds);
    }
    let is_time_valid = request
        .filters
        .valid_time
        .from
        .zip(request.filters.valid_time.until)
        .is_none_or(|(from, until)| from < until);
    if !is_time_valid {
        return Err(super::issue::Error::InvalidTime);
    }
    debug_assert!(is_page_bound_valid);
    debug_assert!(is_time_valid);
    validate_filter_sets(request, policy)
}

pub(super) fn validate_filter_sets(
    request: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let filters = &request.filters;
    let is_filter_count_valid = !filters.families.is_empty()
        && filters.families.len() <= usize::from(policy.max_families)
        && !filters.statuses.is_empty()
        && filters.statuses.len() <= usize::from(policy.max_statuses)
        && !filters.fields.is_empty()
        && filters.fields.len() <= usize::from(policy.max_fields);
    if !is_filter_count_valid {
        return Err(super::issue::Error::InvalidFilters);
    }
    let mut families = alloc::collections::BTreeSet::new();
    let mut statuses = alloc::collections::BTreeSet::new();
    let mut fields = alloc::collections::BTreeSet::new();
    let is_filter_set_unique = filters.families.iter().all(|value| families.insert(*value))
        && filters.statuses.iter().all(|value| statuses.insert(*value))
        && filters.fields.iter().all(|value| fields.insert(*value));
    if !is_filter_set_unique {
        return Err(super::issue::Error::InvalidFilters);
    }
    debug_assert!(!filters.families.is_empty());
    debug_assert!(!filters.fields.is_empty());
    Ok(())
}

pub(super) fn validate_authority(
    request: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let Some(current_time_secs) = request.current_time else {
        return Err(super::issue::Error::MissingCurrentTime);
    };
    let authority = &request.authority;
    let is_principal_bound = authority.principal_identity == request.principal_identity;
    let is_time_current =
        authority.observed_at <= current_time_secs && current_time_secs < authority.valid_until;
    let is_identity_valid = !is_zero(authority.decision_identity);
    if !is_principal_bound || !is_time_current || !is_identity_valid {
        return Err(super::issue::Error::AuthorityExpired);
    }
    let mut scopes = alloc::collections::BTreeSet::new();
    let is_scope_set_valid = !authority.allowed_scopes.is_empty()
        && authority.allowed_scopes.len() <= usize::from(policy.max_authority_scopes)
        && authority
            .allowed_scopes
            .iter()
            .all(|scope| scopes.insert(scope.clone()));
    let is_scope_allowed = authority.allowed_scopes.contains(&request.filters.scope);
    let is_sensitivity_allowed =
        request.filters.sensitivity_ceiling <= authority.sensitivity_ceiling;
    let is_field_set_allowed = request
        .filters
        .fields
        .iter()
        .all(|field| authority.allowed_fields.contains(field));
    if !authority.can_read || !is_scope_set_valid || !is_scope_allowed {
        return Err(super::issue::Error::AuthorityDenied);
    }
    if !is_sensitivity_allowed || !is_field_set_allowed {
        return Err(super::issue::Error::AuthorityDenied);
    }
    let mut fields = alloc::collections::BTreeSet::new();
    if !authority
        .allowed_fields
        .iter()
        .all(|field| fields.insert(*field))
    {
        return Err(super::issue::Error::AuthorityDenied);
    }
    debug_assert!(authority.can_read);
    debug_assert!(is_scope_allowed);
    Ok(())
}

pub(super) fn validate_continuation(
    request: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let Some(continuation) = &request.continuation else {
        return Ok(());
    };
    let is_identity_valid =
        !is_zero(continuation.identity) && !is_zero(continuation.last_content_identity);
    let is_snapshot_bound = continuation.epoch == request.epoch
        && continuation.policy_identity == policy.identity
        && continuation.filters_identity == request.filters.identity;
    let is_ordering_bound = continuation.ordering_identity == policy.ordering_identity;
    if !is_identity_valid || !is_snapshot_bound || !is_ordering_bound {
        return Err(super::issue::Error::StaleContinuation);
    }
    debug_assert_eq!(continuation.epoch, request.epoch);
    debug_assert_eq!(continuation.policy_identity, policy.identity);
    Ok(())
}

pub(super) fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

/// Whether a binding names an absent epoch, policy, filters, ordering, or
/// prior-boundary identity. A plan from [`plan`] binds none.
pub(super) fn has_absent_identity(binding: &super::model::Binding) -> bool {
    is_zero(binding.epoch.content_identity())
        || is_zero(binding.policy_identity)
        || is_zero(binding.filters_identity)
        || is_zero(binding.ordering_identity)
        || binding.boundary_content_identity.is_some_and(is_zero)
}

/// Whether a plan's continuation, when it has one, names itself and binds the
/// plan's own epoch, policy, filters, and ordering, as `validate_continuation`
/// requires of a request. Its boundary content identity belongs to the page
/// binding and is checked there, by `has_absent_identity`.
pub(super) fn is_continuation_bound(plan: &super::model::Plan) -> bool {
    plan.continuation.as_ref().is_none_or(|continuation| {
        !is_zero(continuation.identity)
            && continuation.epoch == plan.epoch
            && continuation.policy_identity == plan.policy_identity
            && continuation.filters_identity == plan.filters.identity
            && continuation.ordering_identity == plan.ordering_identity
    })
}
