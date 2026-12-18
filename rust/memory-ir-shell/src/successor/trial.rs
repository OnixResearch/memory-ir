use super::ReplayPort;

pub(super) struct Portfolio {
    pub root: super::lineage::Bound,
    pub best: super::lineage::Bound,
    pub rows: Vec<super::model::BranchRow>,
    pub branches: Vec<neural_stream_memory_ir_core::successor::study::Branch>,
    pub root_row: super::model::ReplayRow,
    pub best_score: neural_stream_memory_ir_core::successor::study::Score,
    pub gain: u32,
}

pub(super) fn search(
    root: super::lineage::Bound,
    execution: &mut super::execution::Evaluator,
    store: &mut super::artifacts::Store,
) -> Result<Portfolio, super::Error> {
    let observed = execution.replay(root.program, 1)?;
    let root_row = execution.row(&observed, 1)?;
    let mut trial = Portfolio {
        best: root.clone(),
        root,
        rows: Vec::with_capacity(8),
        branches: Vec::with_capacity(8),
        best_score: row_score(&root_row),
        root_row,
        gain: 0,
    };
    for (generation, draws) in [(1_u8, [0, 1, 2, 3]), (2_u8, [4, 5, 6, 7])] {
        generation_run(&mut trial, generation, draws, execution, store)?;
    }
    trial.gain = neural_stream_memory_ir_core::successor::study::productivity(
        row_score(&trial.root_row),
        &trial.branches,
    )?;
    debug_assert_eq!(trial.rows.len(), 8);
    debug_assert_eq!(trial.branches.len(), 8);
    Ok(trial)
}

fn generation_run(
    trial: &mut Portfolio,
    generation: u8,
    draws: [u8; 4],
    execution: &mut super::execution::Evaluator,
    store: &mut super::artifacts::Store,
) -> Result<(), super::Error> {
    let ancestor = trial.best.clone();
    let views = generation_views(trial)?;
    let planned = neural_stream_memory_ir_core::successor::study::propose_with_view(
        ancestor.program,
        Some(draws),
        &views,
    )?;
    for (slot, mut branch) in planned.into_iter().enumerate() {
        let candidate = super::lineage::bind(store, execution, branch.program, Some(&ancestor))?;
        let prescreen = execution.replay(branch.program, 0)?;
        let prescreen = execution.row(&prescreen, 0)?;
        let development = if neural_stream_memory_ir_core::successor::study::prescreen_prunes(
            row_score(&prescreen),
        ) {
            None
        } else {
            let observed = execution.replay(branch.program, 1)?;
            Some(execution.row(&observed, 1)?)
        };
        branch.score = development.as_ref().map(row_score);
        if let Some(score) = branch.score
            && neural_stream_memory_ir_core::successor::study::prefer(score, trial.best_score)
        {
            trial.best = candidate.clone();
            trial.best_score = score;
        }
        trial.rows.push(super::model::BranchRow {
            artifact: super::artifacts::hex(candidate.artifact),
            parent: super::artifacts::hex(ancestor.artifact),
            program: [branch.program.retrieval, branch.program.proposal],
            generation,
            slot: u8::try_from(slot).map_err(|_| super::Error::Binding)?,
            family: if matches!(
                branch.family,
                neural_stream_memory_ir_core::successor::study::Family::Retrieval
            ) {
                "retrieval"
            } else {
                "proposal"
            }
            .to_string(),
            proposer_view: views
                .iter()
                .map(|view| (super::artifacts::hex(view.evidence), view.counters))
                .collect(),
            regression: branch.score.is_some_and(|score| {
                score.memory_correct < row_score(&trial.root_row).memory_correct
            }),
            prescreen,
            development,
        });
        trial.branches.push(branch);
    }
    debug_assert_eq!(planned.len(), 4);
    debug_assert!(trial.rows.len() <= 8);
    Ok(())
}

pub(super) fn finish(
    trial: Portfolio,
    execution: &mut super::execution::Evaluator,
) -> Result<super::model::PortfolioRow, super::Error> {
    let selection = execution.replay(trial.root.program, 2)?;
    let final_rows = execution.replay(trial.root.program, 3)?;
    let best_selection = execution.replay(trial.best.program, 2)?;
    let best_final = execution.replay(trial.best.program, 3)?;
    neural_stream_memory_ir_core::successor::study::compare(&selection, &best_selection)?;
    neural_stream_memory_ir_core::successor::study::compare(&final_rows, &best_final)?;
    let rejected = u32::try_from(
        trial
            .branches
            .iter()
            .filter(|branch| branch.score.is_none())
            .count(),
    )
    .map_err(|_| super::Error::Binding)?;
    let mut advisory_risk = Vec::with_capacity(2);
    for (name, family) in [
        (
            "retrieval",
            neural_stream_memory_ir_core::successor::study::Family::Retrieval,
        ),
        (
            "proposal",
            neural_stream_memory_ir_core::successor::study::Family::Proposal,
        ),
    ] {
        let risk = neural_stream_memory_ir_core::successor::study::surface_risk(
            execution.experiment,
            &trial.branches,
            family,
        )?;
        advisory_risk.push((
            name.to_string(),
            super::artifacts::hex(risk.cohort),
            risk.samples,
            risk.rejections,
        ));
    }
    let best_gain = trial
        .best_score
        .memory_correct
        .saturating_sub(row_score(&trial.root_row).memory_correct);
    debug_assert_eq!(trial.branches.len(), 8);
    debug_assert!(execution.are_portfolios_closed);
    Ok(super::model::PortfolioRow {
        root: super::artifacts::hex(trial.root.artifact),
        program: [trial.root.program.retrieval, trial.root.program.proposal],
        best: [trial.best.program.retrieval, trial.best.program.proposal],
        root_development: trial.root_row,
        branches: trial.rows,
        productivity: trial.gain,
        denominator: 8,
        best_gain,
        rejected,
        advisory_risk,
        selection: execution.row(&selection, 2)?,
        final_rows: execution.row(&final_rows, 3)?,
        best_selection: execution.row(&best_selection, 2)?,
        best_final: execution.row(&best_final, 3)?,
    })
}

fn generation_views(
    trial: &Portfolio,
) -> Result<Vec<neural_stream_memory_ir_core::successor::study::TraceView>, super::Error> {
    let candidate_count = trial
        .rows
        .iter()
        .find(|row| row.artifact == super::artifacts::hex(trial.best.artifact))
        .and_then(|row| row.development.as_ref())
        .map_or(trial.root_row.work[0], |row| row.work[0]);
    debug_assert!(candidate_count <= 32);
    debug_assert!(trial.root_row.work[0] <= 32);
    let spans = [neural_stream_memory_ir_core::successor::study::Span {
        evidence: trial.best.artifact,
        disclosure: neural_stream_memory_ir_core::successor::study::Disclosure::PublicCounter,
        raw: Vec::new(),
        parent_count: trial.root_row.work[0],
        candidate_count,
    }];
    Ok(neural_stream_memory_ir_core::successor::study::trace_view(
        &spans,
        true,
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(1),
    )?)
}

pub(super) const fn row_score(
    row: &super::model::ReplayRow,
) -> neural_stream_memory_ir_core::successor::study::Score {
    neural_stream_memory_ir_core::successor::study::Score {
        tasks: row.score[0],
        memory_correct: row.score[1],
        answer_correct: row.score[2],
    }
}

#[cfg(test)]
mod tests {
    // A generation-view rejection must stop the search instead of becoming a
    // partial portfolio.
    #[test]
    fn search_propagates_generation_view_rejection() {
        let mut execution =
            super::super::execution::Evaluator::new().expect("the frozen evaluator is valid");
        let mut store = super::super::artifacts::Store::new();
        let mut root = super::super::lineage::bind(
            &mut store,
            &execution,
            neural_stream_memory_ir_core::successor::study::Program {
                retrieval: 0,
                proposal: 0,
            },
            None,
        )
        .expect("the root candidate binds");
        root.artifact =
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);

        assert_eq!(
            super::search(root, &mut execution, &mut store).err(),
            Some(super::super::Error::Domain(
                neural_stream_memory_ir_core::successor::Error::MissingIdentity,
            ))
        );
    }
}
