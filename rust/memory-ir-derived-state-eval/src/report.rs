//! Evaluation driver and its three measurements: reliability, diagnosis, and
//! maintenance.

/// How the system under test keeps stored derived state current.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Maintenance {
    /// Raw-retrieval baseline: no invalidation planning and no policy
    /// consultation after the first checkpoint. Records are still written,
    /// retracted, and superseded as events arrive.
    Unplanned,
    /// `plan_invalidation` rooted at every artifact retracted or superseded at
    /// the checkpoint; `Disable` and `Taint` withhold the state, which is not
    /// rebuilt unless a later `Reevaluate` reaches it, and `Reevaluate` re-runs
    /// its rule. Resolutions that are not withheld are put to the conflict
    /// policy at every checkpoint.
    Withhold,
    /// The same roots; every flagged state is rebuilt by its rule, or decided
    /// again by the conflict policy when it is a resolution.
    Rebuild,
    /// Like `Rebuild`, but the closure is also rooted at every record
    /// introduced and every target of an edge linked or unlinked at the
    /// checkpoint, and those targets are re-evaluated. No shell does this
    /// today; it asks whether the same planner sees implicit changes when it is
    /// rooted at them.
    RebuildEveryChange,
}

/// What the system under test retrieves for one question.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Gathering {
    /// Only the families the question names; no derivation is followed.
    Asked,
    /// Those families plus every active artifact reachable backwards from the
    /// question's key, through the inputs a computed state's rule names and
    /// the provenance `query::provenance` validated for stored artifacts.
    Derivation,
}

/// One configuration of the system under test.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Settings {
    /// Maintenance policy.
    pub maintenance: Maintenance,
    /// Gathering policy.
    pub gathering: Gathering,
}

impl Settings {
    /// Pair one maintenance policy with one gathering policy.
    #[must_use]
    pub const fn new(maintenance: Maintenance, gathering: Gathering) -> Self {
        Self {
            maintenance,
            gathering,
        }
    }
}

/// Integer hits over a total; no floating point.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Ratio {
    /// Counted successes.
    pub hits: u32,
    /// Counted cases.
    pub total: u32,
}

impl Ratio {
    /// Build a ratio from explicit counts.
    #[must_use]
    pub const fn new(hits: u32, total: u32) -> Self {
        Self { hits, total }
    }

    /// Whether at least half of a non-empty total are hits, with no more hits
    /// than cases.
    #[must_use]
    pub const fn is_at_least_half(self) -> bool {
        self.total > 0 && self.hits <= self.total && self.hits.saturating_mul(2) >= self.total
    }

    fn count(&mut self, is_hit: bool) {
        self.total = self.total.saturating_add(1);
        if is_hit {
            self.hits = self.hits.saturating_add(1);
        }
    }
}

/// Citation scores of one answer, after MemDerive's citation check. Memory IR
/// returns no per-answer citation, so the records the system under test
/// gathered for the question stand in for its citations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Citation {
    /// Gathered records inside the gold support, over all gathered records.
    pub precision: Ratio,
    /// Gathered records inside the best-covered witness, over that witness.
    pub recall: Ratio,
}

/// One query at one checkpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueryReport {
    /// Query name.
    pub query: &'static str,
    /// Gold answer.
    pub gold: crate::gold::Answer,
    /// Answer of the system under test.
    pub answer: crate::gold::Answer,
    /// Movement of the gold answer from the previous checkpoint.
    pub change: crate::gold::Change,
    /// Citation scores; absent when the gold answer is unknown.
    pub citation: Option<Citation>,
    /// Strongest planner outcome this checkpoint gave any artifact in the
    /// previous or current gold derivation of the query. A root is the
    /// planner's input, not part of its closure, so a root alone flags nothing.
    pub flagged: Option<neural_stream_memory_ir_planner_core::InvalidationOutcome>,
    /// Failure frontier; empty when the answer is correct.
    pub frontier: alloc::vec::Vec<crate::diagnosis::Frontier>,
}

impl QueryReport {
    /// Whether the answer equals gold.
    #[must_use]
    pub fn is_correct(&self) -> bool {
        self.answer == self.gold
    }

    /// Whether the answer is correct and at least half of its citations are
    /// in the support and cover at least half of one witness.
    #[must_use]
    pub fn is_witnessed(&self) -> bool {
        self.is_correct()
            && self.citation.is_some_and(|citation| {
                citation.precision.is_at_least_half() && citation.recall.is_at_least_half()
            })
    }
}

/// Every query at one checkpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckpointReport {
    /// Checkpoint name.
    pub checkpoint: &'static str,
    /// One report per query, in scenario order.
    pub queries: alloc::vec::Vec<QueryReport>,
    /// The merged invalidation closure the maintenance policy computed.
    pub closure: alloc::vec::Vec<(
        &'static str,
        neural_stream_memory_ir_planner_core::InvalidationOutcome,
    )>,
}

/// Answer reliability over every query at every checkpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reliability {
    /// Correct answers.
    pub answers: Ratio,
    /// Correct and witnessed answers, over queries whose gold is known.
    pub witnessed: Ratio,
}

/// Maintenance over consecutive checkpoints, after MemDerive's refresh and
/// preservation rates. Both rates count only transitions whose previous
/// answer was correct, so an answer never right is not counted as lost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MaintenanceMetrics {
    /// Unchanged gold answers still answered correctly.
    pub preservation: Ratio,
    /// Explicit changes answered correctly.
    pub explicit_refresh: Ratio,
    /// Implicit changes answered correctly.
    pub implicit_refresh: Ratio,
    /// Changed transitions still answered with the previous gold answer.
    pub stale: Ratio,
    /// Implicit changes whose derivation the planner flagged. This observes
    /// `plan_invalidation`; gold, not the plan, decides what changed. A root
    /// is the planner's input, not part of its closure, so a root alone flags
    /// nothing.
    pub implicit_flagged: Ratio,
    /// Unchanged answers whose derivation the planner flagged anyway.
    pub unchanged_flagged: Ratio,
}

/// Frontier nodes by class over every wrong answer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiagnosisCounts {
    /// Ungathered frontier nodes.
    pub ungathered: u32,
    /// Unretrievable frontier nodes.
    pub unretrievable: u32,
    /// Misderived frontier nodes.
    pub misderived: u32,
}

/// One scenario evaluated under one setting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evaluation {
    /// Scenario name.
    pub scenario: &'static str,
    /// Configuration of the system under test.
    pub settings: Settings,
    /// One report per checkpoint, in history order.
    pub checkpoints: alloc::vec::Vec<CheckpointReport>,
}

impl Evaluation {
    /// Answer accuracy and witnessed accuracy.
    #[must_use]
    pub fn reliability(&self) -> Reliability {
        let mut answers = Ratio::default();
        let mut witnessed = Ratio::default();
        for query in self.queries() {
            answers.count(query.is_correct());
            if query.gold != crate::gold::Answer::Unknown {
                witnessed.count(query.is_witnessed());
            }
        }
        Reliability { answers, witnessed }
    }

    /// Refresh, preservation, staleness, and the planner observable.
    #[must_use]
    pub fn maintenance(&self) -> MaintenanceMetrics {
        let mut metrics = MaintenanceMetrics {
            preservation: Ratio::default(),
            explicit_refresh: Ratio::default(),
            implicit_refresh: Ratio::default(),
            stale: Ratio::default(),
            implicit_flagged: Ratio::default(),
            unchanged_flagged: Ratio::default(),
        };
        for pair in self.checkpoints.windows(2) {
            for (previous, current) in pair[0].queries.iter().zip(&pair[1].queries) {
                let is_flagged = current.flagged.is_some();
                match current.change {
                    crate::gold::Change::Initial => {}
                    crate::gold::Change::Unchanged => {
                        metrics.unchanged_flagged.count(is_flagged);
                        if previous.is_correct() {
                            metrics.preservation.count(current.is_correct());
                        }
                    }
                    crate::gold::Change::Explicit | crate::gold::Change::Implicit => {
                        metrics.stale.count(current.answer == previous.gold);
                        let is_explicit = current.change == crate::gold::Change::Explicit;
                        if !is_explicit {
                            metrics.implicit_flagged.count(is_flagged);
                        }
                        if previous.is_correct() {
                            let refresh = if is_explicit {
                                &mut metrics.explicit_refresh
                            } else {
                                &mut metrics.implicit_refresh
                            };
                            refresh.count(current.is_correct());
                        }
                    }
                }
            }
        }
        metrics
    }

    /// Frontier nodes by class.
    #[must_use]
    pub fn diagnosis(&self) -> DiagnosisCounts {
        let mut counts = DiagnosisCounts::default();
        for frontier in self.queries().flat_map(|query| &query.frontier) {
            let count = match frontier.class {
                crate::diagnosis::FailureClass::Ungathered => &mut counts.ungathered,
                crate::diagnosis::FailureClass::Unretrievable => &mut counts.unretrievable,
                crate::diagnosis::FailureClass::Misderived => &mut counts.misderived,
            };
            *count = count.saturating_add(1);
        }
        counts
    }

    fn queries(&self) -> impl Iterator<Item = &QueryReport> {
        self.checkpoints
            .iter()
            .flat_map(|checkpoint| &checkpoint.queries)
    }
}

/// Evaluate one scenario under one setting.
///
/// Gold comes from the fixture alone. The system under test is the replay of
/// the same events through `plan_invalidation`, `decide_conflict`, and the
/// epoch-bound query; every answer is read from what that query retrieves.
pub fn evaluate(
    scenario: &crate::fixture::Scenario,
    settings: Settings,
) -> Result<Evaluation, crate::Error> {
    let history = crate::history::History::build(scenario)?;
    let gold = crate::gold::compute(&history)?;
    let replayed = crate::replay::replay(&history, settings.maintenance)?;
    let mut checkpoints = alloc::vec::Vec::with_capacity(history.steps.len());
    for (checkpoint, step) in history.steps.iter().enumerate() {
        let state = &replayed[checkpoint];
        let lookup = match settings.gathering {
            Gathering::Asked => None,
            Gathering::Derivation => Some(crate::surfaces::lookup(
                &history,
                step,
                &state.repository,
                checkpoint,
            )?),
        };
        let input = CheckpointInput {
            history: &history,
            gold: &gold,
            step,
            checkpoint,
            repository: &state.repository,
            closure: &state.closure,
            lookup: lookup.as_ref(),
        };
        let queries = scenario
            .queries
            .iter()
            .enumerate()
            .map(|(position, query)| input.report(position, query))
            .collect::<Result<alloc::vec::Vec<_>, _>>()?;
        checkpoints.push(CheckpointReport {
            checkpoint: step.name,
            queries,
            closure: state
                .closure
                .iter()
                .map(|(index, outcome)| (history.artifact(*index).id, *outcome))
                .collect(),
        });
    }
    Ok(Evaluation {
        scenario: scenario.name,
        settings,
        checkpoints,
    })
}

struct CheckpointInput<'a, 'h> {
    history: &'a crate::history::History<'h>,
    gold: &'a crate::gold::Gold,
    step: &'a crate::history::Step,
    checkpoint: usize,
    repository: &'a crate::replay::Repository,
    closure: &'a alloc::collections::BTreeMap<
        usize,
        neural_stream_memory_ir_planner_core::InvalidationOutcome,
    >,
    /// The provenance lookup, present only when questions gather along their
    /// derivation.
    lookup: Option<&'a alloc::collections::BTreeMap<usize, crate::surfaces::Recorded>>,
}

impl CheckpointInput<'_, '_> {
    fn report(
        &self,
        position: usize,
        query: &crate::fixture::Query,
    ) -> Result<QueryReport, crate::Error> {
        let gold = &self.gold.queries[self.checkpoint][position];
        let keyed = self.history.holders_of(query.key);
        let root_context = self.retrieve(query.families, &keyed)?;
        let root_states = self.states(&root_context);
        let (answer, _) =
            crate::gold::answer_for(self.history, query.key, &|index| root_states[index]);
        let is_correct = answer == gold.answer;
        let citation = (gold.answer != crate::gold::Answer::Unknown)
            .then(|| self.citation(&root_context, gold));
        let frontier = if is_correct {
            alloc::vec::Vec::new()
        } else {
            self.frontier(gold, &root_states)?
        };
        Ok(QueryReport {
            query: query.name,
            gold: gold.answer.clone(),
            answer,
            change: gold.change,
            citation,
            flagged: self.flagged(position, gold),
            frontier,
        })
    }

    fn retrieve(
        &self,
        asked: &[neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily],
        start: &[usize],
    ) -> Result<alloc::collections::BTreeSet<usize>, crate::Error> {
        let families = asked.iter().copied().collect();
        let mut context =
            crate::surfaces::retrieve(self.history, self.repository, self.checkpoint, &families)?;
        if let Some(lookup) = self.lookup {
            context.extend(crate::reader::gather(
                self.history,
                self.step,
                lookup,
                start,
            ));
        }
        Ok(context)
    }

    fn states(
        &self,
        context: &alloc::collections::BTreeSet<usize>,
    ) -> alloc::vec::Vec<Option<&'static str>> {
        crate::reader::context_states(self.history, self.step, self.repository, context)
    }

    fn citation(
        &self,
        context: &alloc::collections::BTreeSet<usize>,
        gold: &crate::gold::QueryGold,
    ) -> Citation {
        let cited: alloc::vec::Vec<usize> = context
            .iter()
            .copied()
            .filter(|index| {
                matches!(
                    self.history.artifact(*index).kind,
                    crate::fixture::Kind::Record(_)
                )
            })
            .collect();
        let precision = Ratio::new(
            count(cited.iter().filter(|index| gold.support.contains(index))),
            count(cited.iter()),
        );
        let mut recall = Ratio::default();
        for witness in &gold.witnesses {
            let covered = Ratio::new(
                count(witness.iter().filter(|index| cited.contains(index))),
                count(witness.iter()),
            );
            let is_better = recall.total == 0
                || u64::from(covered.hits) * u64::from(recall.total)
                    > u64::from(recall.hits) * u64::from(covered.total);
            if is_better {
                recall = covered;
            }
        }
        Citation { precision, recall }
    }

    fn flagged(
        &self,
        position: usize,
        gold: &crate::gold::QueryGold,
    ) -> Option<neural_stream_memory_ir_planner_core::InvalidationOutcome> {
        let previous = self
            .checkpoint
            .checked_sub(1)
            .and_then(|prior| self.gold.queries.get(prior))
            .and_then(|queries| queries.get(position));
        gold.dag
            .keys()
            .chain(previous.into_iter().flat_map(|prior| prior.dag.keys()))
            .filter_map(|index| self.closure.get(index).copied())
            .max()
    }

    fn frontier(
        &self,
        gold: &crate::gold::QueryGold,
        root_states: &[Option<&'static str>],
    ) -> Result<alloc::vec::Vec<crate::diagnosis::Frontier>, crate::Error> {
        let mut node_contexts = alloc::collections::BTreeMap::new();
        for &index in gold.dag.keys() {
            let asked = [self.history.artifact(index).family];
            let context = self.retrieve(&asked, &[index])?;
            node_contexts.insert(index, self.states(&context));
        }
        let probes = crate::diagnosis::Probes {
            artifacts: self.history.scenario.artifacts,
            gold: &self.gold.states[self.checkpoint],
            holders: &gold.holders,
            dag: &gold.dag,
            root_context: root_states,
            node_contexts: &node_contexts,
        };
        Ok(crate::diagnosis::localize(&probes)
            .into_iter()
            .map(|(node, class)| crate::diagnosis::Frontier {
                node: match node {
                    crate::diagnosis::Probe::Root => crate::diagnosis::Node::Query,
                    crate::diagnosis::Probe::Artifact(index) => {
                        crate::diagnosis::Node::Artifact(self.history.artifact(index).id)
                    }
                },
                class,
            })
            .collect())
    }
}

fn count<T>(items: impl Iterator<Item = T>) -> u32 {
    u32::try_from(items.count()).unwrap_or(u32::MAX)
}
