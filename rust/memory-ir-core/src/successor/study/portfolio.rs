/// Explicit mutation family, separate from outcome quality.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family {
    /// Replace memory selection.
    Retrieval,
    /// Replace the descendant proposal procedure.
    Proposal,
}

/// One retained branch, including prescreen rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Branch {
    /// Compiler which proposed this descendant.
    pub parent: super::Program,
    /// Proposed compiler.
    pub program: super::Program,
    /// Assigned family.
    pub family: Family,
    /// Full development result only. None means pruned, not an assumed pass.
    pub score: Option<super::Score>,
}

/// Plan for a disjoint atomic diagnostic. It is not an evaluated candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MergePlan(super::Program);

impl MergePlan {
    /// Compiler requiring a complete fresh replay.
    #[must_use]
    pub const fn program(self) -> super::Program {
        self.0
    }
}

/// Balanced immutable portfolio with explicit recorded random inputs.
// r[impl memory_compiler_successor.search]
pub fn propose(
    parent: super::Program,
    draws: Option<[u8; 4]>,
) -> Result<[Branch; 4], crate::successor::Error> {
    super::admit_program(parent)?;
    let draws = draws.ok_or(crate::successor::Error::InvalidPlan)?;
    let empty = Branch {
        parent,
        program: parent,
        family: Family::Retrieval,
        score: None,
    };
    let mut branches = [empty; 4];
    for (index, draw) in draws.into_iter().enumerate() {
        let step = 1_u8.saturating_add((draw % 2).saturating_add(parent.proposal % 2) % 2);
        let is_retrieval = index % 2 == 0;
        let program = if is_retrieval {
            super::Program {
                retrieval: parent.retrieval.saturating_add(step) % 3,
                ..parent
            }
        } else {
            super::Program {
                proposal: parent.proposal.saturating_add(step) % 3,
                ..parent
            }
        };
        branches[index] = Branch {
            parent,
            program,
            family: if is_retrieval {
                Family::Retrieval
            } else {
                Family::Proposal
            },
            score: None,
        };
    }
    debug_assert_eq!(branches.len(), 4);
    debug_assert!(branches.iter().all(|branch| branch.parent == parent));
    Ok(branches)
}

/// Deliver only typed redacted counters to the fixed proposal procedure.
/// The frozen rotations do not adapt to scores or hidden outcomes.
pub fn propose_with_view(
    parent: super::Program,
    draws: Option<[u8; 4]>,
    views: &[super::TraceView],
) -> Result<[Branch; 4], crate::successor::Error> {
    if views.len() > 16 {
        return Err(crate::successor::Error::InvalidCount);
    }
    for view in views {
        crate::successor::validation::required(view.evidence)?;
    }
    propose(parent, draws)
}

/// Sum only observed full-development gains. Denominator stays eight proposals.
// r[impl memory_compiler_successor.metaproductivity]
// r[impl memory_compiler_successor.prescreen]
pub fn productivity(
    root: super::Score,
    branches: &[Branch],
) -> Result<u32, crate::successor::Error> {
    if branches.len() != 8 || root.tasks == 0 || root.tasks > 32 {
        return Err(crate::successor::Error::InvalidCount);
    }
    if root.memory_correct > root.tasks || root.answer_correct > root.tasks {
        return Err(crate::successor::Error::ReplayMismatch);
    }
    let mut gain = 0_u32;
    for branch in branches {
        super::admit_program(branch.parent)?;
        super::admit_program(branch.program)?;
        if let Some(score) = branch.score {
            if score.tasks != root.tasks || score.memory_correct > score.tasks {
                return Err(crate::successor::Error::ReplayMismatch);
            }
            gain = gain.saturating_add(score.memory_correct.saturating_sub(root.memory_correct));
        }
    }
    debug_assert_eq!(branches.len(), 8);
    debug_assert!(gain <= root.tasks.saturating_mul(8));
    Ok(gain)
}

/// Merge only distinct single-field changes from an exact common base.
/// The caller must also admit source artifacts and run all combined gates.
pub fn merge(
    base: super::Program,
    left: super::Program,
    right: super::Program,
) -> Result<MergePlan, crate::successor::Error> {
    super::admit_program(base)?;
    super::admit_program(left)?;
    super::admit_program(right)?;
    let a = changed(base, left);
    let b = changed(base, right);
    if !matches!(a, 1 | 2) || !matches!(b, 1 | 2) || a == b {
        return Err(crate::successor::Error::MergeConflict);
    }
    let program = if a == 1 {
        super::Program {
            retrieval: left.retrieval,
            proposal: right.proposal,
        }
    } else {
        super::Program {
            retrieval: right.retrieval,
            proposal: left.proposal,
        }
    };
    debug_assert_ne!(a, b);
    debug_assert_ne!(program, base);
    Ok(MergePlan(program))
}

const fn changed(base: super::Program, branch: super::Program) -> u8 {
    let retrieval = if base.retrieval != branch.retrieval {
        1
    } else {
        0
    };
    let proposal = if base.proposal != branch.proposal {
        2
    } else {
        0
    };
    retrieval | proposal
}
