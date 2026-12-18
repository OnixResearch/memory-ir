struct ProposalOutcome {
    row: super::model::ProposalRow,
    controls: Vec<super::Control>,
}

struct CorpusOutcome {
    row: super::model::CorpusRow,
    controls: Vec<super::Control>,
}

struct EvaluationOutcome {
    row: super::model::EvaluationRow,
    verdict: neural_stream_memory_ir_core::patch::EvaluationVerdict,
    controls: Vec<super::Control>,
}

struct PromotionOutcome {
    row: super::model::PromotionRow,
    controls: Vec<super::Control>,
}

/// Run the bounded learned-memory proposal campaign.
pub fn evaluate() -> Result<super::Campaign, crate::patch::Error> {
    let proposal = evaluate_proposal()?;
    let corpus = evaluate_corpus()?;
    let evaluation = evaluate_baselines()?;
    let promotion = evaluate_promotion(evaluation.verdict)?;
    let mut controls = proposal.controls;
    controls.extend(corpus.controls);
    controls.extend(evaluation.controls);
    controls.extend(promotion.controls);
    let is_all_passed = controls.iter().all(|control| control.is_passed);
    let campaign = super::Campaign {
        schema: "neural-stream.learned-memory-patch-campaign.v1",
        model_families: super::controls::model_families(),
        operation_kinds: super::controls::operation_kinds(),
        proposal: proposal.row,
        corpus: corpus.row,
        evaluation: evaluation.row,
        promotion: promotion.row,
        controls,
        is_all_passed,
        non_claims: vec![
            "candidate validity does not prove truth or usefulness",
            "the fixture proposer does not execute neural weights",
            "a promotion plan is not an observed repository commit",
            "the negative result does not justify weakening authority gates",
        ],
    };
    debug_assert_eq!(campaign.controls.len(), 20);
    debug_assert_eq!(campaign.is_all_passed, is_all_passed);
    Ok(campaign)
}

fn evaluate_proposal() -> Result<ProposalOutcome, crate::patch::Error> {
    let mut proposer = super::Proposer::new(super::sample::proposal());
    let plan = crate::patch::compile(&mut proposer, super::sample::compile_input())?;
    let has_conflict = plan.candidate.operations.iter().any(|operation| {
        operation.kind == neural_stream_memory_ir_core::patch::OperationKind::PreserveConflict
    });
    let controls = vec![
        control(
            "all-operation-kinds-candidate-only",
            plan.candidate.operations.len() == 9,
        ),
        control("model-hidden-state-private", proposer.private_width() == 3),
        control(
            "all-model-families-use-one-contract",
            super::controls::all_model_families_admitted(),
        ),
        control("proposal-port-called-once", proposer.calls() == 1),
        control("conflict-preserved", has_conflict),
        control(
            "unbounded-target-rejected",
            super::controls::rejects_unbounded_target(),
        ),
        control(
            "model-note-not-evidence",
            super::controls::rejects_model_note(),
        ),
        control(
            "changed-parent-rejected",
            super::controls::rejects_changed_parent(),
        ),
    ];
    debug_assert_eq!(plan.candidate.operations.len(), 9);
    debug_assert_eq!(controls.len(), 8);
    Ok(ProposalOutcome {
        row: super::controls::proposal_row(&plan),
        controls,
    })
}

fn evaluate_corpus() -> Result<CorpusOutcome, crate::patch::Error> {
    let corpus = neural_stream_memory_ir_core::patch::admit_corpus(super::study::corpus())?;
    let development = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Development,
    )?;
    let selection = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Selection,
    )?;
    let final_rows = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Final,
    )?;
    let is_success_and_failure_retained = corpus.examples().iter().all(|example| {
        example.trajectories.iter().any(|row| row.succeeded)
            && example.trajectories.iter().any(|row| !row.succeeded)
    });
    let is_counterexample_retained = corpus.examples().iter().any(|row| row.is_counterexample);
    debug_assert_eq!(development.len(), 1);
    debug_assert_eq!(final_rows.len(), 3);
    Ok(CorpusOutcome {
        row: super::model::CorpusRow {
            example_count: corpus.examples().len(),
            development_count: development.len(),
            selection_count: selection.len(),
            final_count: final_rows.len(),
            retained_success_and_failure: is_success_and_failure_retained,
            retained_counterexample: is_counterexample_retained,
            family_disjoint: true,
            split_family_identities: super::controls::split_family_identities(&corpus),
        },
        controls: vec![
            control(
                "family-splits-disjoint",
                super::controls::rejects_family_leakage(),
            ),
            control(
                "final-families-hidden-during-development",
                development.len() == 1,
            ),
            control(
                "historical-replay-stable",
                super::controls::is_historical_replay_stable(),
            ),
            control("success-failure-counterexample-retained", {
                is_success_and_failure_retained && is_counterexample_retained
            }),
        ],
    })
}

fn evaluate_baselines() -> Result<EvaluationOutcome, crate::patch::Error> {
    let request = super::study::evaluation();
    let verdict = neural_stream_memory_ir_core::patch::evaluate(&request)?;
    let is_budget_matched = request
        .arms
        .windows(2)
        .all(|pair| pair[0].budget == pair[1].budget);
    let is_model_unselected = verdict
        == neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
            neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
        );
    debug_assert_eq!(request.arms.len(), 4);
    debug_assert!(is_budget_matched);
    Ok(EvaluationOutcome {
        row: super::model::EvaluationRow {
            structural_verdict: "STRUCTURALLY_VALID",
            empirical_verdict: "NO_LEARNED_COMPILER_BENEFIT",
            arms: request.arms.iter().map(super::controls::arm_row).collect(),
        },
        verdict,
        controls: vec![
            control("four-required-baselines", request.arms.len() == 4),
            control("matched-budgets", is_budget_matched),
            control("downstream-harm-blocks-selection", is_model_unselected),
            control("poisoning-and-cascade-reported-separately", {
                request.arms.iter().all(|row| {
                    row.metrics.cascade_correctness_ppm > 0
                        && row.metrics.poisoning_resistance_ppm > 0
                })
            }),
        ],
    })
}

fn evaluate_promotion(
    verdict: neural_stream_memory_ir_core::patch::EvaluationVerdict,
) -> Result<PromotionOutcome, crate::patch::Error> {
    let mut denied_request = super::study::promotion();
    denied_request.verdict = verdict;
    let bindings = super::controls::review_bindings(denied_request);
    let denied_decision = neural_stream_memory_ir_core::patch::decide_promotion(denied_request);
    let mut denied_port = super::study::PromotionAdapter::new();
    let denied_receipt = crate::patch::execute_promotion(denied_decision, &mut denied_port)?;

    let mut self_request = super::study::promotion();
    self_request.reviewer = self_request.proposer;
    let is_self_denied = super::controls::is_denied_without_port(
        self_request,
        neural_stream_memory_ir_core::patch::PromotionDenial::RoleSeparationFailed,
    )?;
    let mut veto_request = super::study::promotion();
    veto_request.judge_veto = true;
    let is_veto_denied = super::controls::is_denied_without_port(
        veto_request,
        neural_stream_memory_ir_core::patch::PromotionDenial::JudgeVetoed,
    )?;

    let approved_decision =
        neural_stream_memory_ir_core::patch::decide_promotion(super::study::promotion());
    let mut approved_port = super::study::PromotionAdapter::new();
    let approved_receipt = crate::patch::execute_promotion(approved_decision, &mut approved_port)?;
    let is_approved_observed = approved_receipt.observation.is_some();
    debug_assert_eq!(denied_port.calls(), 0);
    debug_assert_eq!(approved_port.calls(), 1);
    Ok(PromotionOutcome {
        row: super::model::PromotionRow {
            state: "not-promoted",
            denied_port_called: denied_port.calls() != 0,
            approved_port_called: approved_port.calls() != 0,
            approved_observed: is_approved_observed,
            bindings,
        },
        controls: vec![
            control("losing-candidate-not-promoted", {
                denied_receipt.denial
                    == Some(
                        neural_stream_memory_ir_core::patch::PromotionDenial::CandidateNotSelected,
                    )
                    && denied_port.calls() == 0
            }),
            control("model-self-approval-denied", is_self_denied),
            control("judge-veto-denied", is_veto_denied),
            control("approved-plan-observed-separately", {
                approved_port.calls() == 1 && is_approved_observed
            }),
        ],
    })
}

const fn control(name: &'static str, is_passed: bool) -> super::Control {
    super::Control { name, is_passed }
}
