pub(super) fn decision_row(
    id: &'static str,
    decision: neural_stream_memory_ir_policy_core::resolution::ConflictDecision,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    debug_assert!(!id.is_empty());
    debug_assert!(id.len() <= 64);
    if let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::KeepOpen(value) =
        decision
    {
        return Ok(super::model::DecisionRow {
            id,
            decision: "keep-open",
            selected_claim_blake3: None,
            reason: Some(keep_open_reason(value.reason)),
            use_excluded: value.use_excluded,
            transition_artifact_blake3: None,
            authority_decision_blake3: None,
            effect_planned: false,
            effect_observed: false,
            retained_claims: 0,
            retained_evidence: 0,
        });
    }
    if let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan) =
        decision
    {
        return plan_row(PlanRowInput {
            id,
            decision: "resolve",
            reason: None,
            plan,
        });
    }
    if let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(plan) =
        decision
    {
        let reason = abstention_reason(&plan.next_state);
        return plan_row(PlanRowInput {
            id,
            decision: "abstain",
            reason,
            plan,
        });
    }
    if let neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(plan) =
        decision
    {
        let reason = reopening_reason(&plan.next_state);
        return plan_row(PlanRowInput {
            id,
            decision: "reopen",
            reason,
            plan,
        });
    }
    Err(super::super::issue::PolicyLoadError::Fixture)
}

struct PlanRowInput {
    id: &'static str,
    decision: &'static str,
    reason: Option<&'static str>,
    plan: neural_stream_memory_ir_policy_core::resolution::TransitionPlan,
}

fn plan_row(
    input: PlanRowInput,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    Ok(super::model::DecisionRow {
        id: input.id,
        decision: input.decision,
        selected_claim_blake3: input.plan.effect.selected_claim.map(identity_hex),
        reason: input.reason,
        use_excluded: input.plan.effect.status
            == neural_stream_memory_ir_policy_core::resolution::PlannedStatus::Reopened,
        transition_artifact_blake3: Some(identity_hex(input.plan.effect.artifact_identity)),
        authority_decision_blake3: Some(identity_hex(
            input.plan.effect.authority_decision_identity,
        )),
        effect_planned: true,
        effect_observed: input.plan.effect.effect_observed,
        retained_claims: u16::try_from(input.plan.effect.retained_claims.len())
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
        retained_evidence: u16::try_from(input.plan.effect.retained_evidence.len())
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
    })
}

pub(crate) fn abstention_reason(
    state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
) -> Option<&'static str> {
    if let neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(value) = state
    {
        return Some(match value.reason {
            neural_stream_memory_ir_policy_core::resolution::AbstentionReason::InsufficientSupport => {
                "insufficient-support"
            }
            neural_stream_memory_ir_policy_core::resolution::AbstentionReason::EqualSupport => {
                "equal-support"
            }
            neural_stream_memory_ir_policy_core::resolution::AbstentionReason::CounterexampleVeto => {
                "counterexample-veto"
            }
            neural_stream_memory_ir_policy_core::resolution::AbstentionReason::NoAdmittedSource => {
                "no-admitted-source"
            }
        });
    }
    None
}

pub(crate) fn reopening_reason(
    state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
) -> Option<&'static str> {
    if let neural_stream_memory_ir_policy_core::resolution::ConflictState::Reopened(value) = state {
        return value.reasons.first().copied().map(|reason| match reason {
            neural_stream_memory_ir_policy_core::resolution::ReopenReason::EvidenceRetracted => {
                "evidence-retracted"
            }
            neural_stream_memory_ir_policy_core::resolution::ReopenReason::SupportInvalidated => {
                "support-invalidated"
            }
            neural_stream_memory_ir_policy_core::resolution::ReopenReason::TemporalExpiry => {
                "temporal-expiry"
            }
            neural_stream_memory_ir_policy_core::resolution::ReopenReason::PolicyDrift => {
                "policy-drift"
            }
            neural_stream_memory_ir_policy_core::resolution::ReopenReason::SelectionChanged => {
                "selection-changed"
            }
        });
    }
    None
}

const fn keep_open_reason(
    reason: neural_stream_memory_ir_policy_core::resolution::KeepOpenReason,
) -> &'static str {
    match reason {
        neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ResolverAuthorityRequired => {
            "resolver-authority-required"
        }
        neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ReopeningAuthorityRequired => {
            "reopening-authority-required"
        }
        neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ResolutionStillCurrent => {
            "resolution-still-current"
        }
    }
}

pub(crate) fn expected_cases(cases: &[super::model::DecisionRow]) -> bool {
    let expected = [
        ("resolve-supported", "resolve"),
        ("abstain-equal", "abstain"),
        ("abstain-insufficient", "abstain"),
        ("abstain-counterexample", "abstain"),
        ("model-without-authority", "keep-open"),
        ("expired-authority", "keep-open"),
        ("reopen-retracted-evidence", "reopen"),
        ("reopen-policy-drift", "reopen"),
        ("reopen-temporal-expiry", "reopen"),
    ];
    cases.len() == expected.len()
        && cases
            .iter()
            .zip(expected)
            .all(|(row, expected)| row.id == expected.0 && row.decision == expected.1)
        && cases.iter().all(|row| !row.effect_observed)
}

pub(crate) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
