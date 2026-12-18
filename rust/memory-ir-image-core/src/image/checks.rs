pub(super) fn request(
    input: &super::model::Request,
    policy: super::model::Policy,
) -> Result<i64, super::issue::Error> {
    let Some(current_time_secs) = input.current_time else {
        return Err(super::issue::Error::MissingCurrentTime);
    };
    policy_and_budget(input, policy)?;
    authority(input, policy, current_time_secs)?;
    candidates(input, policy)?;
    progress(input, policy)?;
    debug_assert_eq!(input.policy_identity, policy.identity);
    debug_assert!(input.authority.can_link);
    Ok(current_time_secs)
}

pub(super) fn policy_and_budget(
    input: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    if input.policy_identity != policy.identity {
        return Err(super::issue::Error::PolicyIdentityMismatch);
    }
    let is_policy_valid = !is_zero(policy.identity)
        && !is_zero(policy.ordering_identity)
        && policy.max_candidates > 0
        && policy.max_authority_scopes > 0
        && policy.max_dependencies > 0
        && policy.max_provenance > 0
        && policy.minimum_relevance_ppm <= neural_stream_memory_ir_contracts_core::SCORE_SCALE;
    let budget = input.budget;
    let is_budget_valid = budget.artifact_items > 0
        && budget.context_tokens > 0
        && budget.belief_items > 0
        && budget.experience_items > 0
        && budget.progress_items > 0;
    if !is_policy_valid || !is_budget_valid {
        return Err(super::issue::Error::InvalidBounds);
    }
    if input.candidates.len() > usize::from(policy.max_candidates) {
        return Err(super::issue::Error::InvalidBounds);
    }
    debug_assert!(is_policy_valid);
    debug_assert!(is_budget_valid);
    Ok(())
}

pub(super) fn authority(
    input: &super::model::Request,
    policy: super::model::Policy,
    current_time_secs: i64,
) -> Result<(), super::issue::Error> {
    let facts = &input.authority;
    let is_identity_valid = !is_zero(input.task.task_identity)
        && !is_zero(input.task.state_identity)
        && !is_zero(input.principal_identity)
        && !is_zero(facts.decision_identity);
    let is_principal_bound = facts.principal_identity == input.principal_identity;
    let is_time_current =
        facts.observed_at <= current_time_secs && current_time_secs < facts.valid_until;
    if !is_identity_valid || !is_principal_bound || !is_time_current {
        return Err(super::issue::Error::AuthorityDenied);
    }
    let mut scopes = alloc::collections::BTreeSet::new();
    let is_scope_set_valid = !facts.allowed_scopes.is_empty()
        && facts.allowed_scopes.len() <= usize::from(policy.max_authority_scopes)
        && facts
            .allowed_scopes
            .iter()
            .all(|scope| scopes.insert(scope.clone()));
    if !facts.can_link || !is_scope_set_valid || !facts.allowed_scopes.contains(&input.task.scope) {
        return Err(super::issue::Error::AuthorityDenied);
    }
    debug_assert!(facts.can_link);
    debug_assert!(facts.allowed_scopes.contains(&input.task.scope));
    Ok(())
}

pub(super) fn candidates(
    input: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let mut artifacts = alloc::collections::BTreeSet::new();
    for candidate in &input.candidates {
        let is_artifact_unique = artifacts.insert(candidate.artifact_id.clone());
        let is_content_identity_set_valid =
            !is_zero(candidate.content_identity) && !is_zero(candidate.topic_identity);
        let is_numeric_value_set_valid = candidate.context_tokens > 0
            && candidate.relevance_ppm <= neural_stream_memory_ir_contracts_core::SCORE_SCALE;
        if !is_artifact_unique || !is_content_identity_set_valid {
            return Err(super::issue::Error::InvalidInput);
        }
        if !is_numeric_value_set_valid {
            return Err(super::issue::Error::InvalidInput);
        }
        validate_links(candidate, policy)?;
    }
    debug_assert_eq!(artifacts.len(), input.candidates.len());
    debug_assert!(input.candidates.len() <= usize::from(policy.max_candidates));
    Ok(())
}

pub(super) fn validate_links(
    candidate: &super::model::Candidate,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    if candidate.dependencies.len() > usize::from(policy.max_dependencies)
        || candidate.provenance.len() > usize::from(policy.max_provenance)
    {
        return Err(super::issue::Error::InvalidInput);
    }
    if candidate.provenance.is_empty() {
        return Err(super::issue::Error::MissingProvenance);
    }
    let mut dependencies = alloc::collections::BTreeSet::new();
    let is_dependency_set_valid = candidate
        .dependencies
        .iter()
        .all(|value| value != &candidate.artifact_id && dependencies.insert(value.clone()));
    let mut provenance = alloc::collections::BTreeSet::new();
    let is_provenance_set_valid = candidate
        .provenance
        .iter()
        .copied()
        .all(|value| !is_zero(value) && provenance.insert(value));
    if !is_dependency_set_valid || !is_provenance_set_valid {
        return Err(super::issue::Error::InvalidInput);
    }
    debug_assert!(candidate.dependencies.len() <= usize::from(policy.max_dependencies));
    debug_assert!(!candidate.provenance.is_empty());
    Ok(())
}

pub(super) fn progress(
    input: &super::model::Request,
    policy: super::model::Policy,
) -> Result<(), super::issue::Error> {
    let mut identities = alloc::collections::BTreeSet::new();
    for item in &input.task.progress {
        let is_identity_valid = !is_zero(item.identity) && identities.insert(item.identity);
        let is_provenance_count_valid = !item.provenance.is_empty()
            && item.provenance.len() <= usize::from(policy.max_provenance);
        let mut provenance = alloc::collections::BTreeSet::new();
        let is_provenance_identity_set_valid = item
            .provenance
            .iter()
            .copied()
            .all(|value| !is_zero(value) && provenance.insert(value));
        if !is_identity_valid || !is_provenance_count_valid {
            return Err(super::issue::Error::InvalidInput);
        }
        if !is_provenance_identity_set_valid {
            return Err(super::issue::Error::InvalidInput);
        }
    }
    Ok(())
}

pub(super) fn admission_reason(
    input: &super::model::Request,
    candidate: &super::model::Candidate,
    policy: super::model::Policy,
    current_time_secs: i64,
) -> Option<super::model::ExclusionReason> {
    debug_assert!(!is_zero(candidate.content_identity));
    debug_assert!(!candidate.provenance.is_empty());
    if candidate.status != neural_stream_memory_ir_contracts_core::ArtifactStatus::Active {
        return Some(super::model::ExclusionReason::Status);
    }
    if !is_current(candidate.valid_time, current_time_secs) {
        return Some(super::model::ExclusionReason::Time);
    }
    if candidate.scope != input.task.scope {
        return Some(super::model::ExclusionReason::Scope);
    }
    if candidate.conflict == super::model::ConflictState::Unresolved {
        return Some(super::model::ExclusionReason::Conflict);
    }
    if !candidate.use_authorized {
        return Some(super::model::ExclusionReason::Authority);
    }
    if candidate.sensitivity > input.authority.sensitivity_ceiling {
        return Some(super::model::ExclusionReason::Sensitivity);
    }
    if candidate.relevance_ppm < policy.minimum_relevance_ppm {
        return Some(super::model::ExclusionReason::Relevance);
    }
    if candidate.use_class == super::model::Use::Parametric
        && has_exact_override(input, candidate, current_time_secs)
    {
        return Some(super::model::ExclusionReason::ExactOverride);
    }
    None
}

pub(super) fn has_exact_override(
    input: &super::model::Request,
    candidate: &super::model::Candidate,
    current_time_secs: i64,
) -> bool {
    input.candidates.iter().any(|other| {
        other.use_class == super::model::Use::Constraint
            && other.topic_identity == candidate.topic_identity
            && other.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
            && other.scope == input.task.scope
            && other.conflict != super::model::ConflictState::Unresolved
            && other.use_authorized
            && other.sensitivity <= input.authority.sensitivity_ceiling
            && is_current(other.valid_time, current_time_secs)
    })
}

pub(super) const fn is_current(
    time: neural_stream_memory_ir_contracts_core::ValidTime,
    current_time_secs: i64,
) -> bool {
    let is_after_start = match time.from {
        Some(start) => current_time_secs >= start,
        None => true,
    };
    let is_before_end = match time.until {
        Some(end) => current_time_secs < end,
        None => true,
    };
    is_after_start && is_before_end
}

pub(super) fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}
