//! Reference evaluator: gold answers, derivations, support, and witnesses.
//!
//! Gold is recomputed from the fixture alone at every checkpoint; no model and
//! no Memory IR surface takes part. A query's gold derivation DAG has the query
//! as its root, the holding artifacts with the queried key as the root's
//! children, and below each artifact the positive premises its rule used. The
//! support is every record in that DAG. A witness is a minimal subset of the
//! support from which the same answer derives when every other record is
//! absent, through states that each hold at the checkpoint with the same value
//! (minimal why-provenance); several records stating one fact give several
//! witnesses. A subset that derives the answer through any other state, such as
//! a derived state whose defeater lies outside the support, is no witness.

/// Records in one support above which witness enumeration is refused.
const MAX_WITNESS_SUPPORT: usize = 12;

/// Typed answer to one query.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Answer {
    /// No artifact with the queried key holds.
    Unknown,
    /// Exactly one value holds.
    Value(&'static str),
    /// Several distinct values hold at once, ascending.
    Conflicting(alloc::vec::Vec<&'static str>),
}

impl Answer {
    /// Build the answer for a set of holding values.
    pub(crate) fn from_values(values: alloc::collections::BTreeSet<&'static str>) -> Self {
        let mut values: alloc::vec::Vec<&'static str> = values.into_iter().collect();
        match values.len() {
            0 => Self::Unknown,
            1 => values.pop().map_or(Self::Unknown, Self::Value),
            _ => Self::Conflicting(values),
        }
    }

    /// Return whether the answer includes `value`.
    #[must_use]
    pub fn contains(&self, value: &str) -> bool {
        match self {
            Self::Unknown => false,
            Self::Value(held) => *held == value,
            Self::Conflicting(held) => held.contains(&value),
        }
    }
}

/// How a tracked query's gold answer moved at one checkpoint.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Change {
    /// The first checkpoint: there is nothing to compare with.
    Initial,
    /// The gold answer equals the previous checkpoint's.
    Unchanged,
    /// The answer changed and a record introduced at this checkpoint belongs
    /// to a witness and states a value of the new answer.
    Explicit,
    /// The answer changed and no record introduced at this checkpoint both
    /// belongs to a witness and states a value of the new answer.
    Implicit,
}

/// One node of a gold derivation DAG below the query root.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DerivationNode {
    /// Holding artifact.
    pub artifact: &'static str,
    /// Its gold value.
    pub value: &'static str,
    /// The positive premises its rule used.
    pub inputs: alloc::vec::Vec<&'static str>,
}

/// Gold for one query at one checkpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GoldQuery {
    /// Query name.
    pub query: &'static str,
    /// Gold answer.
    pub answer: Answer,
    /// Movement from the previous checkpoint.
    pub change: Change,
    /// Holding artifacts with the queried key: the children of the root.
    pub holders: alloc::vec::Vec<&'static str>,
    /// Every derivation node below the root, in artifact order.
    pub derivation: alloc::vec::Vec<DerivationNode>,
    /// Every record that contributes to some derivation of the answer.
    pub support: alloc::vec::Vec<&'static str>,
    /// Every minimal subset of the support that derives the answer through
    /// states holding at this checkpoint with the same value. An unknown
    /// answer has neither support nor witnesses.
    pub witnesses: alloc::vec::Vec<alloc::vec::Vec<&'static str>>,
}

/// Gold for every query at one checkpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GoldCheckpoint {
    /// Checkpoint name.
    pub checkpoint: &'static str,
    /// One entry per query, in scenario order.
    pub queries: alloc::vec::Vec<GoldQuery>,
}

/// Recompute gold for every checkpoint and query of `scenario`.
pub fn recompute(
    scenario: &crate::fixture::Scenario,
) -> Result<alloc::vec::Vec<GoldCheckpoint>, crate::Error> {
    let history = crate::history::History::build(scenario)?;
    let gold = compute(&history)?;
    Ok(history
        .steps
        .iter()
        .zip(gold.queries.iter().zip(&gold.states))
        .map(|(step, (queries, states))| GoldCheckpoint {
            checkpoint: step.name,
            queries: scenario
                .queries
                .iter()
                .zip(queries)
                .map(|(query, item)| publish(&history, states, query.name, item))
                .collect(),
        })
        .collect())
}

/// Index-based gold for one query at one checkpoint.
#[derive(Clone, Debug)]
pub(crate) struct QueryGold {
    pub(crate) answer: Answer,
    pub(crate) change: Change,
    pub(crate) holders: alloc::vec::Vec<usize>,
    /// Every DAG node below the root and its premises.
    pub(crate) dag: alloc::collections::BTreeMap<usize, alloc::vec::Vec<usize>>,
    pub(crate) support: alloc::vec::Vec<usize>,
    pub(crate) witnesses: alloc::vec::Vec<alloc::vec::Vec<usize>>,
}

/// Index-based gold for a whole history.
pub(crate) struct Gold {
    /// Per checkpoint, the holding state of every artifact.
    pub(crate) states: alloc::vec::Vec<alloc::vec::Vec<Option<crate::rules::Derived>>>,
    /// Per checkpoint, one entry per query.
    pub(crate) queries: alloc::vec::Vec<alloc::vec::Vec<QueryGold>>,
}

pub(crate) fn compute(history: &crate::history::History<'_>) -> Result<Gold, crate::Error> {
    let mut gold = Gold {
        states: alloc::vec::Vec::with_capacity(history.steps.len()),
        queries: alloc::vec::Vec::with_capacity(history.steps.len()),
    };
    for (position, step) in history.steps.iter().enumerate() {
        let states = states(history, step, &|index| step.is_present(index));
        let mut queries = alloc::vec::Vec::with_capacity(history.scenario.queries.len());
        for (query_index, query) in history.scenario.queries.iter().enumerate() {
            let (answer, holders) = answer_for(history, query.key, &|index| {
                states[index].as_ref().map(|derived| derived.value)
            });
            let dag = derivation(&states, &holders);
            let support: alloc::vec::Vec<usize> = dag
                .keys()
                .copied()
                .filter(|index| {
                    matches!(
                        history.artifact(*index).kind,
                        crate::fixture::Kind::Record(_)
                    )
                })
                .collect();
            let witnesses = if answer == Answer::Unknown {
                alloc::vec::Vec::new()
            } else {
                witnesses(history, step, query, &answer, &support, &states)?
            };
            let previous = position
                .checked_sub(1)
                .and_then(|prior| gold.queries.get(prior))
                .and_then(|prior| prior.get(query_index));
            let change = change(history, step, previous, &answer, &witnesses);
            queries.push(QueryGold {
                answer,
                change,
                holders,
                dag,
                support,
                witnesses,
            });
        }
        gold.states.push(states);
        gold.queries.push(queries);
    }
    Ok(gold)
}

/// Every artifact's holding state when `is_present` selects the records.
pub(crate) fn states(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    is_present: &dyn Fn(usize) -> bool,
) -> alloc::vec::Vec<Option<crate::rules::Derived>> {
    let artifacts = history.scenario.artifacts;
    let mut states: alloc::vec::Vec<Option<crate::rules::Derived>> =
        alloc::vec::Vec::with_capacity(artifacts.len());
    states.resize(artifacts.len(), None);
    for &index in &step.order {
        let derived = crate::rules::derive(
            artifacts,
            &step.edges,
            index,
            is_present(index),
            &|source| states[source].as_ref().map(|derived| derived.value),
        )
        .ok();
        states[index] = derived;
    }
    states
}

/// The answer for `key` and the holding artifacts that give it.
pub(crate) fn answer_for(
    history: &crate::history::History<'_>,
    key: &str,
    state: &dyn Fn(usize) -> Option<&'static str>,
) -> (Answer, alloc::vec::Vec<usize>) {
    let mut values = alloc::collections::BTreeSet::new();
    let mut holders = alloc::vec::Vec::new();
    for index in history.holders_of(key) {
        if let Some(value) = state(index) {
            values.insert(value);
            holders.push(index);
        }
    }
    (Answer::from_values(values), holders)
}

fn derivation(
    states: &[Option<crate::rules::Derived>],
    holders: &[usize],
) -> alloc::collections::BTreeMap<usize, alloc::vec::Vec<usize>> {
    let mut dag = alloc::collections::BTreeMap::new();
    let mut pending: alloc::vec::Vec<usize> = holders.to_vec();
    while let Some(index) = pending.pop() {
        if dag.contains_key(&index) {
            continue;
        }
        let premises = states[index]
            .as_ref()
            .map(|derived| derived.premises.clone())
            .unwrap_or_default();
        pending.extend(premises.iter().copied());
        dag.insert(index, premises);
    }
    dag
}

fn witnesses(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    query: &crate::fixture::Query,
    gold: &Answer,
    support: &[usize],
    held: &[Option<crate::rules::Derived>],
) -> Result<alloc::vec::Vec<alloc::vec::Vec<usize>>, crate::Error> {
    if support.len() > MAX_WITNESS_SUPPORT {
        return Err(crate::Error::SupportTooLarge { query: query.name });
    }
    let mut masks: alloc::vec::Vec<u32> = (0..(1_u32 << support.len())).collect();
    masks.sort_by_key(|mask| (mask.count_ones(), *mask));
    let mut found: alloc::vec::Vec<u32> = alloc::vec::Vec::new();
    for mask in masks {
        if found.iter().any(|witness| witness & mask == *witness) {
            continue;
        }
        let is_member = |index: usize| {
            support
                .binary_search(&index)
                .is_ok_and(|position| mask & (1_u32 << position) != 0)
        };
        let restricted = states(history, step, &|index| {
            step.is_present(index) && is_member(index)
        });
        let (restricted_answer, restricted_holders) = answer_for(history, query.key, &|index| {
            restricted[index].as_ref().map(|derived| derived.value)
        });
        // A subset is a witness only when every state its derivation of the
        // answer passes through holds at the checkpoint with the same value.
        let is_grounded = derivation(&restricted, &restricted_holders)
            .keys()
            .all(|index| {
                restricted[*index].as_ref().map(|derived| derived.value)
                    == held[*index].as_ref().map(|derived| derived.value)
            });
        if restricted_answer == *gold && is_grounded {
            found.push(mask);
        }
    }
    if found.is_empty() {
        return Err(crate::Error::NoWitness { query: query.name });
    }
    Ok(found
        .into_iter()
        .map(|mask| {
            support
                .iter()
                .enumerate()
                .filter(|(position, _)| mask & (1_u32 << position) != 0)
                .map(|(_, index)| *index)
                .collect()
        })
        .collect())
}

fn change(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    previous: Option<&QueryGold>,
    answer: &Answer,
    witnesses: &[alloc::vec::Vec<usize>],
) -> Change {
    let Some(previous) = previous else {
        return Change::Initial;
    };
    if previous.answer == *answer {
        return Change::Unchanged;
    }
    let is_stated = step.introduced_now.iter().any(|record| {
        let is_witnessed = witnesses.iter().any(|witness| witness.contains(record));
        let states_answer = history
            .artifact(*record)
            .kind
            .stated_value()
            .is_some_and(|value| answer.contains(value));
        is_witnessed && states_answer
    });
    if is_stated {
        Change::Explicit
    } else {
        Change::Implicit
    }
}

fn publish(
    history: &crate::history::History<'_>,
    states: &[Option<crate::rules::Derived>],
    query: &'static str,
    gold: &QueryGold,
) -> GoldQuery {
    let id = |index: &usize| history.artifact(*index).id;
    GoldQuery {
        query,
        answer: gold.answer.clone(),
        change: gold.change,
        holders: gold.holders.iter().map(id).collect(),
        derivation: gold
            .dag
            .iter()
            .filter_map(|(index, inputs)| {
                states[*index].as_ref().map(|derived| DerivationNode {
                    artifact: id(index),
                    value: derived.value,
                    inputs: inputs.iter().map(id).collect(),
                })
            })
            .collect(),
        support: gold.support.iter().map(id).collect(),
        witnesses: gold
            .witnesses
            .iter()
            .map(|witness| witness.iter().map(id).collect())
            .collect(),
    }
}
