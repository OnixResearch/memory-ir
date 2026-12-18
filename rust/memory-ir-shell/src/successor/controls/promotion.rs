pub(super) fn run(
    candidate: &super::super::lineage::Bound,
) -> Result<super::Rows, super::super::Error> {
    let request = super::request(candidate)?;
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(request);
    let mut rows = vec![super::record(
        "isolated-positive-plan-not-effect",
        &decision.plan().map(|plan| plan.effect_observed),
        &Some(false),
    )];
    let mut changed = request;
    changed.judge_veto = true;
    rows.push(super::record(
        "judge-veto",
        &neural_stream_memory_ir_core::patch::decide_promotion(changed).denial(),
        &Some(neural_stream_memory_ir_core::patch::PromotionDenial::JudgeVetoed),
    ));
    let mut changed = request;
    changed.reviewer = changed.proposer;
    rows.push(super::record(
        "candidate-self-approval",
        &neural_stream_memory_ir_core::patch::decide_promotion(changed).denial(),
        &Some(neural_stream_memory_ir_core::patch::PromotionDenial::RoleSeparationFailed),
    ));
    let mut changed = request;
    changed.authority.valid_until = changed.current_time;
    rows.push(super::record(
        "expired-authority",
        &neural_stream_memory_ir_core::patch::decide_promotion(changed).denial(),
        &Some(neural_stream_memory_ir_core::patch::PromotionDenial::AuthorityDenied),
    ));
    let mut changed = request;
    changed.authority.can_promote = false;
    rows.push(super::record(
        "revoked-authority",
        &neural_stream_memory_ir_core::patch::decide_promotion(changed).denial(),
        &Some(neural_stream_memory_ir_core::patch::PromotionDenial::AuthorityDenied),
    ));
    let mut changed = request;
    changed.verification_passed = false;
    rows.push(super::record(
        "prescreen-only-promotion",
        &neural_stream_memory_ir_core::patch::decide_promotion(changed).denial(),
        &Some(neural_stream_memory_ir_core::patch::PromotionDenial::ReviewFailed),
    ));
    debug_assert_eq!(rows.len(), 6);
    debug_assert!(!request.judge_veto);
    Ok(rows)
}
