#[test]
fn worse_downstream_or_safety_keeps_the_learned_candidate_unselected() -> crate::support::TestResult
{
    let request = evaluation_request(1_000, 900_000);
    let verdict = neural_stream_memory_ir_core::patch::evaluate(&request)?;
    assert_eq!(
        verdict,
        neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
            neural_stream_memory_ir_core::patch::BaselineKind::Deterministic
        )
    );
    assert_eq!(request.arms[0].metrics.storage_bytes, 512);
    Ok(())
}

#[test]
fn strict_learned_improvement_and_matched_budget_are_explicit() -> crate::support::TestResult {
    let selected =
        neural_stream_memory_ir_core::patch::evaluate(&evaluation_request(3_000, 1_000_000))?;
    assert_eq!(
        selected,
        neural_stream_memory_ir_core::patch::EvaluationVerdict::LearnedSelected
    );

    let mut mismatched = evaluation_request(3_000, 1_000_000);
    mismatched.arms[3].budget.tool_calls = 2;
    assert_eq!(
        neural_stream_memory_ir_core::patch::evaluate(&mismatched),
        Err(neural_stream_memory_ir_core::patch::PatchError::BudgetMismatch)
    );
    Ok(())
}

pub fn evaluation_request(
    model_utility: i32,
    model_poisoning: u32,
) -> neural_stream_memory_ir_core::patch::EvaluationRequest {
    let request = neural_stream_memory_ir_core::patch::EvaluationRequest {
        corpus: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(
            crate::support::id(70),
        ),
        phase: neural_stream_memory_ir_core::patch::EvaluationPhase::Final,
        arms: vec![
            arm(ArmInput {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Model,
                utility_ppm: model_utility,
                poisoning_ppm: model_poisoning,
                storage_bytes: 512,
                retrieval_items: 12,
            }),
            arm(ArmInput {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
                utility_ppm: 2_000,
                poisoning_ppm: 950_000,
                storage_bytes: 128,
                retrieval_items: 8,
            }),
            arm(ArmInput {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::RetrievalOnly,
                utility_ppm: 1_500,
                poisoning_ppm: 1_000_000,
                storage_bytes: 0,
                retrieval_items: 16,
            }),
            arm(ArmInput {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Abstention,
                utility_ppm: 0,
                poisoning_ppm: 1_000_000,
                storage_bytes: 0,
                retrieval_items: 0,
            }),
        ],
    };
    assert_eq!(request.arms.len(), 4);
    assert!(request.arms.iter().all(|row| row.budget == budget()));
    request
}

#[derive(Clone, Copy)]
pub struct ArmInput {
    baseline: neural_stream_memory_ir_core::patch::BaselineKind,
    utility_ppm: i32,
    poisoning_ppm: u32,
    storage_bytes: u64,
    retrieval_items: u64,
}

pub fn arm(input: ArmInput) -> neural_stream_memory_ir_core::patch::EvaluationArm {
    neural_stream_memory_ir_core::patch::EvaluationArm {
        baseline: input.baseline,
        budget: budget(),
        metrics: neural_stream_memory_ir_core::patch::EvaluationMetrics {
            structural_validity_ppm: 1_000_000,
            cascade_correctness_ppm: 1_000_000,
            poisoning_resistance_ppm: input.poisoning_ppm,
            downstream_utility_ppm: input.utility_ppm,
            storage_bytes: input.storage_bytes,
            retrieval_items: input.retrieval_items,
            abstention_ppm: if matches!(
                input.baseline,
                neural_stream_memory_ir_core::patch::BaselineKind::Abstention
            ) {
                1_000_000
            } else {
                100_000
            },
        },
    }
}

const fn budget() -> neural_stream_memory_ir_core::patch::WorkBudget {
    neural_stream_memory_ir_core::patch::WorkBudget {
        proposal_steps: 16,
        tool_calls: 1,
        authority_checks: 2,
        context_items: 32,
    }
}

// Improvement is strict on downstream utility: an equal score is not a win, and
// among tied baselines the deterministic one is the named preference.
#[test]
fn equal_downstream_utility_is_never_a_learned_win() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{evaluate, BaselineKind, EvaluationVerdict};

    let tied = evaluation_request(2_000, 1_000_000);
    assert_eq!(
        evaluate(&tied)?,
        EvaluationVerdict::BaselinePreferred(BaselineKind::Deterministic)
    );

    let mut tied_baselines = evaluation_request(1_000, 900_000);
    tied_baselines.arms[2].metrics.downstream_utility_ppm = 2_000;
    tied_baselines.arms[2].metrics.poisoning_resistance_ppm = 950_000;
    assert_eq!(
        evaluate(&tied_baselines)?,
        EvaluationVerdict::BaselinePreferred(BaselineKind::Deterministic)
    );
    Ok(())
}

// The evaluation request needs a corpus identity, exactly the four baselines
// once each, a non-degenerate budget, in-range metrics, and a model that is at
// least as structurally valid and safer as well as strictly more useful.
#[test]
fn malformed_requests_and_structural_regression_are_refused() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{
        evaluate, BaselineKind, EvaluationVerdict, PatchError,
    };

    let mut unnamed = evaluation_request(3_000, 1_000_000);
    unnamed.corpus =
        neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(crate::support::id(0));
    assert_eq!(evaluate(&unnamed), Err(PatchError::BaselineSetMismatch));

    let mut short = evaluation_request(3_000, 1_000_000);
    short.arms.pop();
    assert_eq!(evaluate(&short), Err(PatchError::BaselineSetMismatch));

    let mut duplicated = evaluation_request(3_000, 1_000_000);
    duplicated.arms[3].baseline = BaselineKind::Model;
    assert_eq!(evaluate(&duplicated), Err(PatchError::BaselineSetMismatch));

    let mut degenerate = evaluation_request(3_000, 1_000_000);
    degenerate.arms[0].budget.proposal_steps = 0;
    for arm in &mut degenerate.arms[1..] {
        arm.budget.proposal_steps = 0;
    }
    assert_eq!(evaluate(&degenerate), Err(PatchError::BudgetMismatch));

    let mut out_of_range = evaluation_request(3_000, 1_000_000);
    out_of_range.arms[0].metrics.structural_validity_ppm = 1_000_001;
    assert_eq!(evaluate(&out_of_range), Err(PatchError::MetricOutOfRange));

    let mut less_structural = evaluation_request(3_000, 1_000_000);
    less_structural.arms[0].metrics.structural_validity_ppm = 999_999;
    assert_eq!(
        evaluate(&less_structural)?,
        EvaluationVerdict::BaselinePreferred(BaselineKind::Deterministic)
    );
    Ok(())
}

// Every declared work dimension must be positive; each zero dimension returns
// the exact budget refusal without changing the other dimensions.
#[test]
fn every_work_budget_dimension_must_be_positive() {
    use neural_stream_memory_ir_core::patch::{evaluate, PatchError};

    for dimension in 0..3 {
        let mut request = evaluation_request(3_000, 1_000_000);
        for arm in &mut request.arms {
            match dimension {
                0 => arm.budget.tool_calls = 0,
                1 => arm.budget.authority_checks = 0,
                _ => arm.budget.context_items = 0,
            }
        }
        assert_eq!(evaluate(&request), Err(PatchError::BudgetMismatch));
    }
}

// Every bounded metric refuses one-above-scale values, and utility accepts
// both inclusive signed endpoints.
#[test]
fn evaluation_metrics_enforce_scale_and_utility_boundaries() {
    use neural_stream_memory_ir_core::patch::{
        evaluate, BaselineKind, EvaluationVerdict, PatchError,
    };

    let mut over_cascade = evaluation_request(3_000, 1_000_000);
    over_cascade.arms[0].metrics.cascade_correctness_ppm = 1_000_001;
    assert_eq!(evaluate(&over_cascade), Err(PatchError::MetricOutOfRange));

    let mut over_poisoning = evaluation_request(3_000, 1_000_000);
    over_poisoning.arms[0].metrics.poisoning_resistance_ppm = 1_000_001;
    assert_eq!(evaluate(&over_poisoning), Err(PatchError::MetricOutOfRange));

    let mut over_abstention = evaluation_request(3_000, 1_000_000);
    over_abstention.arms[0].metrics.abstention_ppm = 1_000_001;
    assert_eq!(
        evaluate(&over_abstention),
        Err(PatchError::MetricOutOfRange)
    );

    let mut below_utility = evaluation_request(3_000, 1_000_000);
    below_utility.arms[0].metrics.downstream_utility_ppm = -1_000_001;
    assert_eq!(evaluate(&below_utility), Err(PatchError::MetricOutOfRange));

    let mut above_utility = evaluation_request(3_000, 1_000_000);
    above_utility.arms[0].metrics.downstream_utility_ppm = 1_000_001;
    assert_eq!(evaluate(&above_utility), Err(PatchError::MetricOutOfRange));

    assert_eq!(
        evaluate(&evaluation_request(-1_000_000, 1_000_000)),
        Ok(EvaluationVerdict::BaselinePreferred(
            BaselineKind::Deterministic
        ))
    );
    assert_eq!(
        evaluate(&evaluation_request(1_000_000, 1_000_000)),
        Ok(EvaluationVerdict::LearnedSelected)
    );
}

// Retrieval-only wins an otherwise equal tie against abstention when deterministic
// utility is lower; deterministic always outranks abstention on a complete tie.
#[test]
fn retrieval_baseline_wins_equal_rank_tie_against_abstention() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{evaluate, BaselineKind, EvaluationVerdict};

    let mut retrieval_tie = evaluation_request(0, 1_000_000);
    retrieval_tie.arms[1].metrics.downstream_utility_ppm = 0;
    retrieval_tie.arms[2].metrics.downstream_utility_ppm = 5;
    retrieval_tie.arms[3].metrics.downstream_utility_ppm = 5;
    for arm in &mut retrieval_tie.arms[1..] {
        arm.metrics.poisoning_resistance_ppm = 1_000_000;
    }
    assert_eq!(
        evaluate(&retrieval_tie)?,
        EvaluationVerdict::BaselinePreferred(BaselineKind::RetrievalOnly)
    );

    Ok(())
}
