use super::ReplayPort;
mod report;

struct Completed {
    parent: super::model::PortfolioRow,
    candidate_row: super::model::PortfolioRow,
    merged: super::model::ReplayRow,
    controls: super::controls::Rows,
}

/// Execute the preregistered study. No production publisher or signing service exists.
// r[impl memory_compiler_successor.metaproductivity]
// r[impl memory_compiler_successor.receipt]
pub fn run() -> Result<super::Campaign, super::Error> {
    let mut execution = super::execution::Evaluator::new()?;
    let mut store = super::artifacts::Store::new();
    let parent = super::lineage::bind(
        &mut store,
        &execution,
        neural_stream_memory_ir_core::successor::study::Program {
            retrieval: 0,
            proposal: 0,
        },
        None,
    )?;
    let candidate = super::lineage::bind(
        &mut store,
        &execution,
        neural_stream_memory_ir_core::successor::study::Program {
            retrieval: 0,
            proposal: 1,
        },
        Some(&parent),
    )?;
    let controls = super::controls::run(&parent, &candidate, &mut execution, &store)?;
    if controls.iter().any(|row| !row.1) {
        return Err(super::Error::FailedControls(
            controls
                .iter()
                .filter(|row| !row.1)
                .map(|row| format!("{}: {}", row.0, row.2))
                .collect(),
        ));
    }
    let parent_trial = super::trial::search(parent.clone(), &mut execution, &mut store)?;
    let candidate_trial = super::trial::search(candidate.clone(), &mut execution, &mut store)?;
    neural_stream_memory_ir_core::successor::study::close_portfolios(
        &parent_trial.branches,
        &candidate_trial.branches,
    )?;
    execution.are_portfolios_closed = true;
    let merge_source = parent_trial.rows[0].artifact.clone();
    let merge_program = parent_trial.rows[0].program;
    let parent_row = super::trial::finish(parent_trial, &mut execution)?;
    let candidate_row = super::trial::finish(candidate_trial, &mut execution)?;
    let plan = neural_stream_memory_ir_core::successor::study::merge(
        parent.program,
        super::decode_program(&merge_program)?,
        candidate.program,
    )?;
    let observed = execution.replay(plan.program(), 4)?;
    let merged = execution.row(&observed, 4)?;
    let mut campaign = assemble(
        Completed {
            parent: parent_row,
            candidate_row,
            merged,
            controls,
        },
        &candidate,
        &execution,
    )?;
    campaign.merge_sources = [merge_source, super::artifacts::hex(candidate.artifact)];
    campaign.artifacts = store.entries.into_iter().collect();
    super::canonical(&campaign)?;
    debug_assert_eq!(campaign.branch_count()?, 16);
    debug_assert!(campaign.controls_passed());
    Ok(campaign)
}

fn assemble(
    completed: Completed,
    candidate: &super::lineage::Bound,
    execution: &super::execution::Evaluator,
) -> Result<super::Campaign, super::Error> {
    let Completed {
        parent,
        candidate_row,
        merged,
        controls,
    } = completed;
    let is_gain = gate(&parent, &candidate_row);
    let mut promotion = super::controls::request(candidate)?;
    // The positive isolated control supplies no real external review or judge evidence.
    promotion.review_passed = false;
    promotion.verification_passed = false;
    promotion.judge_veto = true;
    promotion.authority.can_promote = false;
    promotion.authority.decision_identity = execution.roots.authority;
    if !is_gain {
        promotion.verdict =
            neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
                neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
            );
    }
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(promotion);
    if decision.plan().is_some() {
        return Err(super::Error::Control("unexpected production promotion"));
    }
    let spans = [neural_stream_memory_ir_core::successor::study::Span {
        evidence: execution.experiment,
        disclosure: neural_stream_memory_ir_core::successor::study::Disclosure::PublicCounter,
        raw: Vec::new(),
        parent_count: parent.denominator,
        candidate_count: candidate_row.denominator,
    }];
    let views = neural_stream_memory_ir_core::successor::study::trace_view(
        &spans,
        true,
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(8),
    )?;
    debug_assert!(decision.denial().is_some());
    debug_assert!(execution.are_portfolios_closed);
    Ok(super::Campaign {
        schema: "neural-stream.successor-campaign.v1".to_string(),
        preregistration: super::artifacts::hex(execution.experiment),
        portfolios: vec![parent, candidate_row],
        artifacts: Vec::new(),
        merge: merged,
        merge_sources: [String::new(), String::new()],
        trace_views: views
            .iter()
            .map(|view| (super::artifacts::hex(view.evidence), view.counters))
            .collect(),
        controls,
        empirical_verdict: if is_gain {
            "BOUNDED_SUCCESSOR_GAIN"
        } else {
            "NO_RECURSIVE_GAIN"
        }
        .to_string(),
        release_state: "parent-retained:no-external-production-authority".to_string(),
        promotion_denial: format!("{:?}", decision.denial()),
        evaluation_calls: execution.evaluation_calls,
        verification_calls: execution.verification_calls,
        roots: report::root_bindings(execution.roots),
        roles: report::roles(),
        non_claims: report::non_claims(),
    })
}

fn gate(parent: &super::model::PortfolioRow, candidate: &super::model::PortfolioRow) -> bool {
    neural_stream_memory_ir_core::successor::study::evaluate_gate(
        [
            &parent.selection,
            &parent.final_rows,
            &parent.best_selection,
            &parent.best_final,
        ]
        .map(super::trial::row_score),
        [
            &candidate.selection,
            &candidate.final_rows,
            &candidate.best_selection,
            &candidate.best_final,
        ]
        .map(super::trial::row_score),
        neural_stream_memory_ir_core::successor::study::Gains {
            parent: parent.productivity,
            candidate: candidate.productivity,
        },
    )
}
