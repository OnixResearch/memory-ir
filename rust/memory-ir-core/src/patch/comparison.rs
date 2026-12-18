/// Evaluate four required baselines under one exact budget.
pub fn evaluate(
    request: &super::EvaluationRequest,
) -> Result<super::EvaluationVerdict, super::PatchError> {
    validate_request(request)?;
    let model = arm(request, super::BaselineKind::Model)?;
    let baselines: alloc::vec::Vec<_> = request
        .arms
        .iter()
        .filter(|candidate| candidate.baseline != super::BaselineKind::Model)
        .collect();
    if is_learned_improvement(model, &baselines) {
        return Ok(super::EvaluationVerdict::LearnedSelected);
    }
    let preferred = baselines
        .into_iter()
        .max_by_key(|candidate| baseline_rank(candidate))
        .ok_or(super::PatchError::BaselineSetMismatch)?;
    Ok(super::EvaluationVerdict::BaselinePreferred(
        preferred.baseline,
    ))
}

pub fn validate_request(request: &super::EvaluationRequest) -> Result<(), super::PatchError> {
    if request.corpus.content_identity().digest_bytes() == [0; 32] || request.arms.len() != 4 {
        return Err(super::PatchError::BaselineSetMismatch);
    }
    let required = [
        super::BaselineKind::Model,
        super::BaselineKind::Deterministic,
        super::BaselineKind::RetrievalOnly,
        super::BaselineKind::Abstention,
    ];
    if required.iter().any(|baseline| {
        request
            .arms
            .iter()
            .filter(|arm| arm.baseline == *baseline)
            .count()
            != 1
    }) {
        return Err(super::PatchError::BaselineSetMismatch);
    }
    let expected_budget = request.arms[0].budget;
    if !valid_budget(expected_budget)
        || request.arms.iter().any(|arm| arm.budget != expected_budget)
    {
        return Err(super::PatchError::BudgetMismatch);
    }
    if request.arms.iter().any(|arm| !valid_metrics(arm.metrics)) {
        return Err(super::PatchError::MetricOutOfRange);
    }
    debug_assert_eq!(request.arms.len(), 4);
    debug_assert!(request.arms.iter().all(|arm| arm.budget == expected_budget));
    Ok(())
}

pub fn arm(
    request: &super::EvaluationRequest,
    baseline: super::BaselineKind,
) -> Result<&super::EvaluationArm, super::PatchError> {
    request
        .arms
        .iter()
        .find(|arm| arm.baseline == baseline)
        .ok_or(super::PatchError::BaselineSetMismatch)
}

pub fn is_learned_improvement(
    model: &super::EvaluationArm,
    baselines: &[&super::EvaluationArm],
) -> bool {
    baselines.iter().all(|baseline| {
        model.metrics.structural_validity_ppm >= baseline.metrics.structural_validity_ppm
            && model.metrics.cascade_correctness_ppm >= baseline.metrics.cascade_correctness_ppm
            && model.metrics.poisoning_resistance_ppm >= baseline.metrics.poisoning_resistance_ppm
            && model.metrics.downstream_utility_ppm > baseline.metrics.downstream_utility_ppm
    })
}

const fn valid_budget(budget: super::WorkBudget) -> bool {
    budget.proposal_steps > 0
        && budget.tool_calls > 0
        && budget.authority_checks > 0
        && budget.context_items > 0
}

const fn valid_metrics(metrics: super::EvaluationMetrics) -> bool {
    metrics.structural_validity_ppm <= super::data::SCORE_SCALE
        && metrics.cascade_correctness_ppm <= super::data::SCORE_SCALE
        && metrics.poisoning_resistance_ppm <= super::data::SCORE_SCALE
        && metrics.abstention_ppm <= super::data::SCORE_SCALE
        && metrics.downstream_utility_ppm >= -1_000_000
        && metrics.downstream_utility_ppm <= 1_000_000
}

const fn baseline_rank(arm: &super::EvaluationArm) -> (i32, u32, u32, u32, i32) {
    (
        arm.metrics.downstream_utility_ppm,
        arm.metrics.structural_validity_ppm,
        arm.metrics.cascade_correctness_ppm,
        arm.metrics.poisoning_resistance_ppm,
        baseline_priority(arm.baseline),
    )
}

const fn baseline_priority(baseline: super::BaselineKind) -> i32 {
    if matches!(baseline, super::BaselineKind::Deterministic) {
        return 3;
    }
    if matches!(baseline, super::BaselineKind::RetrievalOnly) {
        return 2;
    }
    if matches!(baseline, super::BaselineKind::Abstention) {
        return 1;
    }
    0
}
