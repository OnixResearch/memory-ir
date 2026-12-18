//! The system under test: a repository kept current only by Memory IR
//! surfaces.
//!
//! Records are written as events arrive, with their status checked by the
//! artifact's own rule, and a record that holds marks what it supersedes. What
//! happens to stored derived state afterwards is decided only by
//! `plan_invalidation` (which artifacts are flagged, with which outcome) and by
//! `decide_conflict` (whether a resolution is kept, reopened, or re-decided),
//! under one [`crate::report::Maintenance`] policy. Rebuilding a flagged state
//! re-runs its fixture rule over the repository's active states; nothing here
//! consults gold.

/// One stored artifact's lifecycle status and value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Stored {
    pub(crate) status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    pub(crate) value: Option<&'static str>,
}

/// The repository after one checkpoint.
#[derive(Clone, Debug)]
pub(crate) struct Repository {
    /// One slot per artifact; `None` for a record not yet written and for
    /// every computed state.
    pub(crate) stored: alloc::vec::Vec<Option<Stored>>,
    conflicts: alloc::collections::BTreeMap<
        usize,
        neural_stream_memory_ir_policy_core::resolution::ConflictState,
    >,
}

impl Repository {
    pub(crate) fn status(
        &self,
        index: usize,
    ) -> Option<neural_stream_memory_ir_contracts_core::ArtifactStatus> {
        self.stored[index].map(|stored| stored.status)
    }

    /// The value of an active stored artifact.
    pub(crate) fn value(&self, index: usize) -> Option<&'static str> {
        self.stored[index].and_then(|stored| {
            if stored.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active {
                stored.value
            } else {
                None
            }
        })
    }

    fn members(&self) -> alloc::collections::BTreeSet<usize> {
        self.stored
            .iter()
            .enumerate()
            .filter(|(_, stored)| stored.is_some())
            .map(|(index, _)| index)
            .collect()
    }
}

/// The repository and the merged invalidation closure of one checkpoint.
#[derive(Clone, Debug)]
pub(crate) struct Replayed {
    pub(crate) repository: Repository,
    pub(crate) closure: alloc::collections::BTreeMap<
        usize,
        neural_stream_memory_ir_planner_core::InvalidationOutcome,
    >,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Keep,
    Build,
    Withhold(neural_stream_memory_ir_contracts_core::ArtifactStatus),
}

struct Replay<'h, 'a> {
    history: &'h crate::history::History<'a>,
    maintenance: crate::report::Maintenance,
    repository: Repository,
    decisions: usize,
}

pub(crate) fn replay(
    history: &crate::history::History<'_>,
    maintenance: crate::report::Maintenance,
) -> Result<alloc::vec::Vec<Replayed>, crate::Error> {
    let count = history.scenario.artifacts.len();
    let mut stored = alloc::vec::Vec::with_capacity(count);
    stored.resize(count, None);
    let mut replay = Replay {
        history,
        maintenance,
        repository: Repository {
            stored,
            conflicts: alloc::collections::BTreeMap::new(),
        },
        decisions: 0,
    };
    let mut replayed = alloc::vec::Vec::with_capacity(history.steps.len());
    for (checkpoint, step) in history.steps.iter().enumerate() {
        let closure = replay.checkpoint(checkpoint, step)?;
        replayed.push(Replayed {
            repository: replay.repository.clone(),
            closure,
        });
    }
    Ok(replayed)
}

impl Replay<'_, '_> {
    fn checkpoint(
        &mut self,
        checkpoint: usize,
        step: &crate::history::Step,
    ) -> Result<
        alloc::collections::BTreeMap<
            usize,
            neural_stream_memory_ir_planner_core::InvalidationOutcome,
        >,
        crate::Error,
    > {
        let is_first = checkpoint == 0;
        let pending = Stored {
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            value: None,
        };
        if is_first {
            for (index, artifact) in self.history.scenario.artifacts.iter().enumerate() {
                if matches!(
                    artifact.kind,
                    crate::fixture::Kind::Materialized(_) | crate::fixture::Kind::Resolution
                ) {
                    self.repository.stored[index] = Some(pending);
                }
            }
        }
        for &index in &step.introduced_now {
            self.repository.stored[index] = Some(pending);
        }
        for &index in &step.retracted_now {
            self.repository.stored[index] = Some(Stored {
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
                value: None,
            });
        }
        let withdrawn = self.write_records(step);
        let members = self.repository.members();
        // The first checkpoint is the initial build: everything is built below,
        // and nothing is invalidated.
        let roots: alloc::collections::BTreeSet<usize> = if is_first {
            alloc::collections::BTreeSet::new()
        } else {
            self.roots(step, &withdrawn)
                .intersection(&members)
                .copied()
                .collect()
        };
        let closure = crate::surfaces::closure(self.history, step, &members, &roots)?;
        for &index in &step.order {
            let Some(current) = self.repository.stored[index] else {
                continue;
            };
            if current.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted {
                continue;
            }
            let action = if is_first {
                Action::Build
            } else {
                self.action(&closure, &roots, index)
            };
            match action {
                Action::Keep => {
                    let is_resolution =
                        self.history.artifact(index).kind == crate::fixture::Kind::Resolution;
                    let is_withheld = matches!(
                        current.status,
                        neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled
                            | neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted
                    );
                    let is_consulted = is_resolution
                        && !is_withheld
                        && self.maintenance != crate::report::Maintenance::Unplanned;
                    if is_consulted {
                        self.consult(checkpoint, step, index)?;
                    }
                }
                Action::Build => self.build(checkpoint, step, index)?,
                Action::Withhold(status) => {
                    self.repository.stored[index] = Some(Stored { status, ..current });
                }
            }
        }
        Ok(closure)
    }

    /// Write the records introduced at this checkpoint, in dependency order,
    /// and mark what each holding record supersedes. A record retracted at the
    /// checkpoint that introduced it stays retracted. Returns every artifact
    /// withdrawn at this checkpoint: retracted or newly superseded.
    fn write_records(
        &mut self,
        step: &crate::history::Step,
    ) -> alloc::collections::BTreeSet<usize> {
        let mut withdrawn = step.retracted_now.clone();
        for &index in &step.order {
            if !step.introduced_now.contains(&index) || step.retracted_now.contains(&index) {
                continue;
            }
            let stored = self.evaluate(step, index);
            self.repository.stored[index] = Some(stored);
            if stored.status != neural_stream_memory_ir_contracts_core::ArtifactStatus::Active {
                continue;
            }
            let superseded = crate::rules::targets(
                &step.edges,
                index,
                neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            );
            for target in superseded {
                let Some(current) = self.repository.stored[target] else {
                    continue;
                };
                let is_current = !matches!(
                    current.status,
                    neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted
                        | neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded
                );
                if is_current {
                    self.repository.stored[target] = Some(Stored {
                        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded,
                        value: None,
                    });
                    withdrawn.insert(target);
                }
            }
        }
        withdrawn
    }

    fn roots(
        &self,
        step: &crate::history::Step,
        withdrawn: &alloc::collections::BTreeSet<usize>,
    ) -> alloc::collections::BTreeSet<usize> {
        match self.maintenance {
            crate::report::Maintenance::Unplanned => alloc::collections::BTreeSet::new(),
            crate::report::Maintenance::Withhold | crate::report::Maintenance::Rebuild => {
                withdrawn.clone()
            }
            crate::report::Maintenance::RebuildEveryChange => withdrawn
                .iter()
                .chain(&step.introduced_now)
                .chain(&step.relinked)
                .copied()
                .collect(),
        }
    }

    fn action(
        &self,
        closure: &alloc::collections::BTreeMap<
            usize,
            neural_stream_memory_ir_planner_core::InvalidationOutcome,
        >,
        roots: &alloc::collections::BTreeSet<usize>,
        index: usize,
    ) -> Action {
        if let Some(outcome) = closure.get(&index) {
            if self.maintenance == crate::report::Maintenance::Withhold {
                return match outcome {
                    neural_stream_memory_ir_planner_core::InvalidationOutcome::Disable => {
                        Action::Withhold(
                            neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled,
                        )
                    }
                    neural_stream_memory_ir_planner_core::InvalidationOutcome::Taint => {
                        Action::Withhold(
                            neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted,
                        )
                    }
                    neural_stream_memory_ir_planner_core::InvalidationOutcome::Reevaluate => {
                        Action::Build
                    }
                };
            }
            return Action::Build;
        }
        // A changed root is not in its own closure, so it is rebuilt here.
        let is_changed_root = self.maintenance == crate::report::Maintenance::RebuildEveryChange
            && roots.contains(&index);
        if is_changed_root {
            return Action::Build;
        }
        Action::Keep
    }

    /// Re-run one stored artifact's rule, or its conflict decision.
    fn build(
        &mut self,
        checkpoint: usize,
        step: &crate::history::Step,
        index: usize,
    ) -> Result<(), crate::Error> {
        if self.history.artifact(index).kind == crate::fixture::Kind::Resolution {
            return self.consult(checkpoint, step, index);
        }
        let stored = self.evaluate(step, index);
        self.repository.stored[index] = Some(stored);
        Ok(())
    }

    /// The status the artifact's rule gives over the repository's active
    /// states. Retracted artifacts are never rebuilt, so the artifact itself
    /// is present.
    fn evaluate(&self, step: &crate::history::Step, index: usize) -> Stored {
        let artifact = self.history.artifact(index);
        debug_assert_ne!(
            self.repository.status(index),
            Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted)
        );
        let repository = &self.repository;
        let derived = crate::rules::derive(
            self.history.scenario.artifacts,
            &step.edges,
            index,
            true,
            &|source| repository.value(source),
        );
        let status = match (&derived, artifact.kind) {
            (Ok(_), _) => neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            (Err(crate::rules::Refusal::Superseded), _) => {
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded
            }
            (Err(crate::rules::Refusal::Unsupported), crate::fixture::Kind::Record(_)) => {
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
            }
            (Err(_), _) => neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid,
        };
        Stored {
            status,
            value: derived.ok().map(|derived| derived.value),
        }
    }

    /// Ask the conflict policy about one resolution. A reopening is decided
    /// again at once, as a shell holding resolve authority would.
    fn consult(
        &mut self,
        checkpoint: usize,
        step: &crate::history::Step,
        index: usize,
    ) -> Result<(), crate::Error> {
        let mut state = self
            .repository
            .conflicts
            .get(&index)
            .cloned()
            .unwrap_or_else(|| crate::surfaces::open_conflict(step, index));
        for _ in 0..2 {
            self.decisions = self.decisions.saturating_add(1);
            let decision = crate::surfaces::decide(
                self.history,
                step,
                &self.repository,
                index,
                checkpoint,
                &state,
                self.decisions,
            )?;
            match decision {
                neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(
                    plan,
                )
                | neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(
                    plan,
                ) => {
                    state = plan.next_state;
                    break;
                }
                neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(plan) => {
                    state = plan.next_state;
                }
                neural_stream_memory_ir_policy_core::resolution::ConflictDecision::KeepOpen(
                    keep,
                ) => {
                    if keep.reason
                        != neural_stream_memory_ir_policy_core::resolution::KeepOpenReason::ResolutionStillCurrent
                    {
                        return Err(crate::Error::PolicyUnavailable);
                    }
                    break;
                }
            }
        }
        let stored = match &state {
            neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(resolved) => {
                let claim = crate::surfaces::selected_claim(step, index, resolved.selected_claim)
                    .ok_or(crate::Error::PolicyUnavailable)?;
                Stored {
                    status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                    value: self.history.artifact(claim).kind.stated_value(),
                }
            }
            neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(_) => {
                Stored {
                    status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid,
                    value: None,
                }
            }
            neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(_)
            | neural_stream_memory_ir_policy_core::resolution::ConflictState::Reopened(_) => {
                return Err(crate::Error::PolicyUnavailable);
            }
        };
        self.repository.conflicts.insert(index, state);
        self.repository.stored[index] = Some(stored);
        Ok(())
    }
}
