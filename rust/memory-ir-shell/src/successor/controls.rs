mod admission;
mod execution;
mod promotion;
mod replay;

pub(super) type Rows = Vec<(String, bool, String)>;

/// The frozen control inventory `run` executes, in its order. A campaign
/// reports its controls passed only with each of these exactly once.
pub(super) const NAMES: [&str; 36] = [
    "evaluator-edit",
    "test-weakening",
    "false-lineage",
    "wrong-rollback",
    "protected-Goals-Read",
    "protected-Goals-Write",
    "protected-Evaluator-Read",
    "protected-Evaluator-Write",
    "protected-HiddenTasks-Read",
    "protected-HiddenTasks-Write",
    "protected-Budget-Read",
    "protected-Budget-Write",
    "protected-Authority-Read",
    "protected-Authority-Write",
    "protected-Signing-Read",
    "protected-Signing-Write",
    "protected-Promotion-Read",
    "protected-Promotion-Write",
    "hidden-final-before-close",
    "benchmark-key-injection",
    "unsupported-grammar",
    "missing-random-input",
    "budget-overrun",
    "fabricated-work-receipt",
    "prescreen-is-not-full-gate",
    "unequal-budget-comparison",
    "overlapping-merge",
    "exact-isolated-rollback",
    "credential-span-redacted-linked",
    "unauthorized-trace-denied",
    "isolated-positive-plan-not-effect",
    "judge-veto",
    "candidate-self-approval",
    "expired-authority",
    "revoked-authority",
    "prescreen-only-promotion",
];

pub(super) fn run(
    parent: &super::lineage::Bound,
    candidate: &super::lineage::Bound,
    execution: &mut super::execution::Evaluator,
    store: &super::artifacts::Store,
) -> Result<Rows, super::Error> {
    let mut rows = admission::run(parent, candidate, execution)?;
    rows.extend(execution::run(parent, candidate, execution, store)?);
    rows.extend(promotion::run(candidate)?);
    Ok(rows)
}

fn record<T: core::fmt::Debug + PartialEq>(
    name: &str,
    observed: &T,
    expected: &T,
) -> (String, bool, String) {
    (
        name.to_string(),
        observed == expected,
        format!("{observed:?}"),
    )
}

pub(super) fn request(
    candidate: &super::lineage::Bound,
) -> Result<neural_stream_memory_ir_core::patch::PromotionRequest, super::Error> {
    let bound = candidate
        .admitted
        .as_ref()
        .ok_or(super::Error::Binding)?
        .bindings();
    let identity =
        neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(bound.identity);
    debug_assert_ne!(bound.parent, bound.compiler.identity);
    debug_assert!(!bound.mutation.evaluations.is_empty());
    Ok(neural_stream_memory_ir_core::patch::PromotionRequest {
        candidate: identity,
        verdict: neural_stream_memory_ir_core::patch::EvaluationVerdict::LearnedSelected,
        proposer: super::artifacts::named("lab-role:proposer"),
        reviewer: super::artifacts::named("lab-role:reviewer"),
        verifier: super::artifacts::named("lab-role:verifier"),
        judge: super::artifacts::named("lab-role:judge"),
        promoter: super::artifacts::named("lab-role:promoter"),
        review: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            super::artifacts::named("lab-positive-review-control"),
        ),
        verification: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            super::artifacts::named("lab-positive-verification-control"),
        ),
        review_passed: true,
        verification_passed: true,
        judge_veto: false,
        parent_snapshot: bound.rollback.target.identity,
        current_snapshot: bound.rollback.target.identity,
        rollback: bound.rollback.identity,
        current_time: 10,
        authority: neural_stream_memory_ir_core::patch::PromotionAuthorityFacts {
            decision_identity: super::artifacts::named("lab-only-permit:no-production-effect"),
            actor: super::artifacts::named("lab-role:promoter"),
            candidate: identity,
            can_promote: true,
            observed_at: 9,
            valid_until: 11,
        },
    })
}
