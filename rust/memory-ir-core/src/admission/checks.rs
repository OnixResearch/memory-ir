pub(super) fn command_shape(
    command: &super::model::AdmitEvidenceCommand,
    policy: super::model::Policy,
) -> Result<(), super::outcome::Rejection> {
    validate_policy(command, policy)?;
    validate_identities(command)?;
    validate_limits(command, policy)?;
    validate_payload_role(command)?;
    validate_time(command.time, policy)?;
    validate_source(command)?;
    validate_sensitivity(command)?;
    Ok(())
}

pub(super) fn current_authority(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    let authority = &command.authority;
    let is_identity_present = !is_zero(authority.decision_identity);
    let is_window_valid = authority.observed_at < authority.valid_until;
    let is_record_current = command
        .time
        .recorded_at
        .is_some_and(|now| now >= authority.observed_at && now < authority.valid_until);
    if !is_identity_present || !is_window_valid {
        return Err(super::outcome::Rejection::AuthorityExpired);
    }
    if !is_record_current {
        return Err(super::outcome::Rejection::AuthorityExpired);
    }
    let mut scopes = alloc::collections::BTreeSet::new();
    let is_scope_count_valid = authority.allowed_roles.len() <= 4;
    let is_scope_set_unique = authority
        .allowed_roles
        .iter()
        .all(|role| scopes.insert(*role));
    let is_role_allowed = authority.allowed_roles.contains(&command.role);
    let is_action_allowed = authority.can_admit && authority.can_persist;
    if !is_scope_count_valid || !is_scope_set_unique {
        return Err(super::outcome::Rejection::AuthorityDenied);
    }
    if !is_role_allowed || !is_action_allowed {
        return Err(super::outcome::Rejection::AuthorityDenied);
    }
    debug_assert!(authority.allowed_roles.len() <= 4);
    debug_assert!(authority.observed_at < authority.valid_until);
    Ok(())
}

pub(super) fn validate_policy(
    command: &super::model::AdmitEvidenceCommand,
    policy: super::model::Policy,
) -> Result<(), super::outcome::Rejection> {
    if policy.policy_identity != command.policy_identity {
        return Err(super::outcome::Rejection::PolicyIdentityMismatch);
    }
    let is_count_policy_valid = policy.max_provenance > 0 && policy.max_prior_admissions > 0;
    let is_time_policy_valid =
        policy.max_input_age_seconds > 0 && policy.max_future_skew_seconds >= 0;
    if is_zero(policy.policy_identity) || !is_count_policy_valid {
        return Err(super::outcome::Rejection::InvalidPolicy);
    }
    if !is_time_policy_valid || !policy.quarantine_restricted {
        return Err(super::outcome::Rejection::InvalidPolicy);
    }
    debug_assert!(policy.max_provenance > 0);
    debug_assert!(policy.max_input_age_seconds > 0);
    Ok(())
}

pub(super) fn validate_identities(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    let identities = [
        command.admission_identity,
        command.idempotency_identity,
        command.content_identity,
        command.source.source_identity,
        command.provenance_identity,
        command.time.temporal_identity,
        command.repository_parent.content_identity(),
    ];
    if identities.into_iter().any(is_zero) {
        return Err(super::outcome::Rejection::MissingIdentity);
    }
    debug_assert!(!command.artifact_id.as_str().is_empty());
    debug_assert!(!is_zero(command.content_identity));
    Ok(())
}

pub(super) fn validate_limits(
    command: &super::model::AdmitEvidenceCommand,
    policy: super::model::Policy,
) -> Result<(), super::outcome::Rejection> {
    if command.provenance.len() > usize::from(policy.max_provenance)
        || command.prior_admissions.len() > usize::from(policy.max_prior_admissions)
    {
        return Err(super::outcome::Rejection::InputLimitExceeded);
    }
    let mut provenance = alloc::collections::BTreeSet::new();
    if !command
        .provenance
        .iter()
        .copied()
        .all(|identity| !is_zero(identity) && provenance.insert(identity))
    {
        return Err(super::outcome::Rejection::DuplicateProvenance);
    }
    let mut admission_ids = alloc::collections::BTreeSet::new();
    let mut retry_ids = alloc::collections::BTreeSet::new();
    if !command.prior_admissions.iter().all(|prior| {
        let identities = [
            prior.admission_identity,
            prior.idempotency_identity,
            prior.content_identity,
            prior.source_identity,
            prior.provenance_identity,
            prior.temporal_identity,
            prior.receipt_identity,
        ];
        !identities.into_iter().any(is_zero)
            && admission_ids.insert(prior.admission_identity)
            && retry_ids.insert(prior.idempotency_identity)
    }) {
        return Err(super::outcome::Rejection::InputLimitExceeded);
    }
    debug_assert!(command.provenance.len() <= usize::from(policy.max_provenance));
    debug_assert!(command.prior_admissions.len() <= usize::from(policy.max_prior_admissions));
    Ok(())
}

pub(super) fn validate_payload_role(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    let is_compatible = payload_role_compatible(command);
    if !is_compatible {
        return Err(super::outcome::Rejection::PayloadRoleMismatch);
    }
    if command.role == super::model::EvidenceInputRole::DerivedSummary
        && (command.provenance.is_empty() || command.provenance.contains(&command.content_identity))
    {
        return Err(super::outcome::Rejection::MissingDerivedProvenance);
    }
    debug_assert!(is_compatible);
    debug_assert!(command.payload.schema_version() > 0);
    Ok(())
}

pub(super) fn payload_role_compatible(command: &super::model::AdmitEvidenceCommand) -> bool {
    let role = command.role;
    if role == super::model::EvidenceInputRole::DerivedSummary {
        return command.payload.family()
            == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim;
    }
    let expected = if role == super::model::EvidenceInputRole::Observation {
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation
    } else if role == super::model::EvidenceInputRole::Assertion {
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion
    } else if role == super::model::EvidenceInputRole::Execution {
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution
    } else {
        return false;
    };
    evidence_kind(command, expected)
}

pub(super) fn evidence_kind(
    command: &super::model::AdmitEvidenceCommand,
    expected: neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind,
) -> bool {
    command.payload.family()
        == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
        && command.payload.evidence_kind() == Some(expected)
}

pub(super) fn validate_source(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    let expected = expected_source_role(command.role);
    if command.source.role != expected {
        return Err(super::outcome::Rejection::SourceRoleMismatch);
    }
    if !command.source.authenticated || command.source.authentication_identity.is_none_or(is_zero) {
        return Err(super::outcome::Rejection::SourceUnauthenticated);
    }
    debug_assert!(command.source.authenticated);
    debug_assert!(command.source.authentication_identity.is_some());
    Ok(())
}

pub(super) const fn expected_source_role(
    role: super::model::EvidenceInputRole,
) -> super::model::SourceRole {
    if matches!(role, super::model::EvidenceInputRole::Observation) {
        super::model::SourceRole::Instrument
    } else if matches!(role, super::model::EvidenceInputRole::Assertion) {
        super::model::SourceRole::Principal
    } else if matches!(role, super::model::EvidenceInputRole::Execution) {
        super::model::SourceRole::Executor
    } else {
        super::model::SourceRole::Model
    }
}

pub(super) fn validate_time(
    time: super::model::TimeFacts,
    policy: super::model::Policy,
) -> Result<(), super::outcome::Rejection> {
    let (Some(captured_at), Some(recorded_at)) = (time.captured_at, time.recorded_at) else {
        return Err(super::outcome::Rejection::MissingTime);
    };
    let future_limit_secs = recorded_at.saturating_add(policy.max_future_skew_seconds);
    let is_reversed = time
        .valid_time
        .from
        .zip(time.valid_time.until)
        .is_some_and(|(from, until)| until <= from);
    let is_stale = recorded_at.saturating_sub(captured_at) > policy.max_input_age_seconds;
    let is_future = captured_at > future_limit_secs
        || time
            .valid_time
            .from
            .is_some_and(|from| from > future_limit_secs);
    if is_reversed || is_stale || is_future {
        return Err(super::outcome::Rejection::InvalidTime);
    }
    debug_assert!(captured_at <= future_limit_secs);
    debug_assert!(!is_reversed);
    Ok(())
}

pub(super) fn validate_sensitivity(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    if matches!(
        command.sensitivity,
        super::model::SensitivityFacts::Public | super::model::SensitivityFacts::Restricted
    ) {
        return Ok(());
    }
    if let super::model::SensitivityFacts::SecretDetected { detector_identity } =
        command.sensitivity
    {
        return if is_zero(detector_identity) {
            Err(super::outcome::Rejection::MissingIdentity)
        } else {
            Ok(())
        };
    }
    validate_redaction(command)
}

pub(super) fn validate_redaction(
    command: &super::model::AdmitEvidenceCommand,
) -> Result<(), super::outcome::Rejection> {
    let super::model::SensitivityFacts::Redacted {
        source_content_identity,
        redaction_identity,
        information_loss,
    } = command.sensitivity
    else {
        return Err(super::outcome::Rejection::InvalidRedaction);
    };
    let is_source_valid =
        !is_zero(source_content_identity) && source_content_identity != command.content_identity;
    let is_observation_valid = !is_zero(redaction_identity) && information_loss;
    if !is_source_valid || !is_observation_valid {
        return Err(super::outcome::Rejection::InvalidRedaction);
    }
    Ok(())
}

pub(super) fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}
