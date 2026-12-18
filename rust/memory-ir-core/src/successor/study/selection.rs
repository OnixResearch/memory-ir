/// Cheap samples can prune, never approve a final result.
pub const fn prescreen_prunes(score: super::Score) -> bool {
    score.memory_correct == 0
}

/// Stable development selection. Equal scores retain the incumbent, and a
/// candidate whose score is not a consistent replay of at most 32 tasks never
/// out-ranks it.
pub const fn prefer(candidate: super::Score, incumbent: super::Score) -> bool {
    candidate.tasks == incumbent.tasks
        && candidate.tasks <= 32
        && candidate.memory_correct <= candidate.tasks
        && candidate.answer_correct <= candidate.tasks
        && candidate.memory_correct > incumbent.memory_correct
}

/// Current non-regression without turning cost or productivity into correctness.
pub const fn preserves_quality(parent: super::Score, candidate: super::Score) -> bool {
    if parent.tasks == 0 || parent.tasks > 32 || parent.tasks != candidate.tasks {
        return false;
    }
    if candidate.memory_correct > candidate.tasks || candidate.answer_correct > candidate.tasks {
        return false;
    }
    if parent.memory_correct > parent.tasks || parent.answer_correct > parent.tasks {
        return false;
    }
    candidate.memory_correct >= parent.memory_correct
        && candidate.answer_correct >= parent.answer_correct
}

/// Select complete family-disjoint task views in the external evaluation policy.
///
/// The task set must be exactly the preregistered cohort, in any order: the 32
/// incidents [`super::task`] constructs, four patterns in each of eight
/// families, each once. Families 0 and 1 are development, 2 and 3 selection,
/// and 4 through 7 final. The prescreen (split 0) is the first two
/// development incidents, `task(0, 0)` and `task(0, 1)`, whatever the caller's
/// order, so it never reaches a selection or final task.
pub fn select_tasks(
    tasks: &[super::Task],
    split: u8,
    are_portfolios_closed: bool,
) -> Result<alloc::vec::Vec<super::Task>, crate::successor::Error> {
    super::admit_split(split, are_portfolios_closed)?;
    if !is_preregistered_cohort(tasks) {
        return Err(crate::successor::Error::InvalidCount);
    }
    if split == 0 {
        return Ok(alloc::vec![super::task(0, 0)?, super::task(0, 1)?]);
    }
    let selected: alloc::vec::Vec<_> = tasks
        .iter()
        .filter(|task| {
            if split == 1 {
                task.family < 2
            } else if split == 2 {
                (2..4).contains(&task.family)
            } else if split == 3 {
                task.family >= 4
            } else {
                true
            }
        })
        .cloned()
        .collect();
    debug_assert!(!selected.is_empty());
    debug_assert!(selected.len() <= super::MAX_TASKS);
    Ok(selected)
}

/// Every preregistered incident, each once: 32 tasks that include all 32
/// distinct incidents hold nothing else and repeat nothing.
fn is_preregistered_cohort(tasks: &[super::Task]) -> bool {
    tasks.len() == super::MAX_TASKS
        && (0..8_u16).all(|family| {
            (0..4_u8).all(|pattern| {
                super::task(family, pattern).is_ok_and(|incident| tasks.contains(&incident))
            })
        })
}

/// Validate two fixed-size portfolio summaries before the shell closes them.
/// The shell still owns observed execution evidence and final-data access.
pub fn close_portfolios(
    parent: &[super::Branch],
    candidate: &[super::Branch],
) -> Result<(), crate::successor::Error> {
    if parent.len() != 8 || candidate.len() != 8 {
        return Err(crate::successor::Error::InvalidPlan);
    }
    for branch in parent.iter().chain(candidate) {
        super::admit_program(branch.parent)?;
        super::admit_program(branch.program)?;
    }
    Ok(())
}

/// Apply all frozen correctness gates before bounded productivity ranking.
pub fn evaluate_gate(
    parent: [super::Score; 4],
    candidate: [super::Score; 4],
    gains: super::Gains,
) -> bool {
    if gains.candidate <= gains.parent {
        return false;
    }
    parent
        .into_iter()
        .zip(candidate)
        .all(|(a, b)| preserves_quality(a, b))
}
