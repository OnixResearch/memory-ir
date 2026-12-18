//! The independent evaluator: ground rule instances and a fixpoint over them.
//!
//! Nothing here calls `rules::derive`, `gold`, or any Memory IR surface. The
//! fixture is turned into ground facts, every rule instance is enumerated from
//! those facts, and evaluation fires instances whose premises all hold until
//! no instance fires. Each fired instance keeps its premise list, so a
//! derivation names the exact premises the fragment used.

use crate::fragment;
use neural_stream_memory_ir_derived_state_eval::fixture::{Event, Kind, Scenario};
use neural_stream_memory_ir_derived_state_eval::gold::Answer;
use neural_stream_memory_ir_planner_core::RelationKind;
use std::collections::{BTreeMap, BTreeSet};

/// Resource limits the run binds to; a run that needs more is exhausted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Most ground rule instances one checkpoint may enumerate.
    pub max_instances: usize,
    /// Most rounds a fixpoint may take.
    pub max_rounds: usize,
    /// Most derivation nodes one answer may explain before truncation.
    pub max_explanation: usize,
}

impl Limits {
    /// The limits every comparison in this suite uses.
    pub const FROZEN: Self = Self {
        max_instances: 4096,
        max_rounds: 256,
        max_explanation: 256,
    };
}

/// What a run is bound to: the fixture, the checkpoint, and the revisions of
/// the fact schema, rules and evaluator semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding<'a> {
    /// Fixture name the run claims.
    pub fixture: &'a str,
    /// Checkpoint name the run claims.
    pub checkpoint: &'a str,
    /// Fact schema revision.
    pub fact_schema: &'a str,
    /// Rule revision.
    pub rule_revision: &'a str,
    /// Evaluator semantics revision.
    pub semantics: &'a str,
    /// Resource limits.
    pub limits: Limits,
}

/// Why a binding cannot be honoured.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingMismatch {
    /// The fixture name differs from the one supplied.
    Fixture,
    /// The checkpoint name differs from the one supplied.
    Checkpoint,
    /// The fact schema is not the frozen one.
    FactSchema,
    /// The rule revision is not the frozen one.
    RuleRevision,
    /// The semantics revision is not the frozen one.
    Semantics,
}

impl BindingMismatch {
    /// The mismatch as a stable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fixture => "binding.fixture",
            Self::Checkpoint => "binding.checkpoint",
            Self::FactSchema => "binding.fact-schema",
            Self::RuleRevision => "binding.rule-revision",
            Self::Semantics => "binding.semantics",
        }
    }
}

impl Binding<'_> {
    /// Refuse a binding that does not name the supplied fixture and checkpoint
    /// or the frozen revisions.
    pub fn check(&self, scenario: &Scenario, checkpoint: &str) -> Result<(), BindingMismatch> {
        if self.fixture != scenario.name {
            return Err(BindingMismatch::Fixture);
        }
        if self.checkpoint != checkpoint {
            return Err(BindingMismatch::Checkpoint);
        }
        if self.fact_schema != fragment::FACT_SCHEMA {
            return Err(BindingMismatch::FactSchema);
        }
        if self.rule_revision != fragment::RULE_REVISION {
            return Err(BindingMismatch::RuleRevision);
        }
        if self.semantics != fragment::SEMANTICS_REVISION {
            return Err(BindingMismatch::Semantics);
        }
        Ok(())
    }
}

/// Which rule fired for one artifact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rule {
    /// A record the history still holds.
    Record,
    /// A derived state whose every input held.
    Derived,
}

impl Rule {
    /// The rule as a stable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Record => "r1.record",
            Self::Derived => "r2.derived",
        }
    }
}

/// One ground rule instance: its head artifact and its premises.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instance {
    /// Index into the fixture's artifacts.
    pub artifact: usize,
    /// Rule that produced the head.
    pub rule: Rule,
    /// Premise artifact indices, ascending.
    pub premises: Vec<usize>,
}

/// One derivation node of an answer: the artifact, its value, the rule and the
/// exact premises that rule used.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Witness {
    /// Artifact identity, never a payload byte.
    pub artifact: &'static str,
    /// Value the artifact carries.
    pub value: &'static str,
    /// Rule label.
    pub rule: &'static str,
    /// Premise artifact identities, ascending.
    pub premises: Vec<&'static str>,
}

/// One query's answer with its derivation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Verdict {
    /// Query name.
    pub query: &'static str,
    /// Answer shape and values.
    pub answer: Answer,
    /// Holding artifacts with the queried key, ascending.
    pub holders: Vec<&'static str>,
    /// Derivation nodes below the answer root, in artifact order.
    pub derivation: Vec<Witness>,
    /// Whether the explanation was cut at the limit.
    pub truncated_explanation: bool,
}

/// What one run produced. Every arm that is not `Complete` is distinct from an
/// empty successful answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Every query evaluated; explanations complete or explicitly truncated.
    Complete {
        /// One verdict per query, in fixture order.
        verdicts: Vec<Verdict>,
        /// Ground instances that fired.
        fired: usize,
        /// Facts the fixpoint derived.
        tuples: usize,
    },
    /// The fixture uses semantics outside the fragment.
    Unsupported {
        /// Exclusion label.
        reason: &'static str,
    },
    /// The fixture history cannot be read as declared.
    Incomplete {
        /// What is missing or contradictory in the input.
        reason: &'static str,
    },
    /// The run needed more than its limits allow.
    Exhausted {
        /// Instances or rounds that were attempted.
        attempted: usize,
    },
    /// The binding does not name this fixture, checkpoint or revision.
    Error {
        /// Mismatch or error label.
        reason: &'static str,
    },
}

/// Which evaluator the run uses: the honest one, or a named mutant that the
/// comparison must reject.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Variant {
    /// Every premise of a derived artifact must hold.
    Honest,
    /// One holding premise is enough (a mutant the suite must detect).
    ExistentialInput,
    /// The first premise is dropped from the rule (a mutant).
    DropFirstPremise,
    /// Record retraction is ignored (a mutant).
    IgnoreRetraction,
    /// A derivation node forgets one of its premises (a mutant).
    ForgetPremise,
}

/// Derived state at one checkpoint: which artifacts are present, which edges
/// are recorded, and the ground instances the fragment enumerates.
struct View {
    present: BTreeSet<&'static str>,
    retracted: BTreeSet<&'static str>,
    edges: BTreeSet<(RelationKind, &'static str, &'static str)>,
}

fn view(scenario: &Scenario, checkpoint: &str) -> Result<View, &'static str> {
    let mut view = View {
        present: BTreeSet::new(),
        retracted: BTreeSet::new(),
        edges: BTreeSet::new(),
    };
    let mut reached = false;
    for step in scenario.checkpoints {
        if reached {
            break;
        }
        for event in step.events {
            match *event {
                Event::Introduce(id) => {
                    if !scenario.artifacts.iter().any(|artifact| artifact.id == id) {
                        return Err("introduction names an unknown artifact");
                    }
                    if view.retracted.contains(id) {
                        return Err("introduction after a retraction");
                    }
                    view.present.insert(id);
                }
                Event::Retract(id) => {
                    if !scenario.artifacts.iter().any(|artifact| artifact.id == id) {
                        return Err("retraction names an unknown artifact");
                    }
                    if !view.present.remove(id) {
                        return Err("retraction of a record that is not present");
                    }
                    view.retracted.insert(id);
                }
                Event::Link(edge) => {
                    view.edges.insert((edge.relation, edge.source, edge.target));
                }
                Event::Unlink(edge) => {
                    if !view
                        .edges
                        .remove(&(edge.relation, edge.source, edge.target))
                    {
                        return Err("unlink of an edge that is not recorded");
                    }
                }
            }
        }
        if step.name == checkpoint {
            reached = true;
        }
    }
    if !reached {
        return Err("checkpoint is not in the history");
    }
    Ok(view)
}

fn index_of(scenario: &Scenario, id: &str) -> Result<usize, &'static str> {
    scenario
        .artifacts
        .iter()
        .position(|artifact| artifact.id == id)
        .ok_or("edge or premise names an unknown artifact")
}

fn instances(
    scenario: &Scenario,
    view: &View,
    variant: Variant,
    limits: Limits,
) -> Result<Vec<Instance>, Outcome> {
    let mut grounded = Vec::new();
    for (index, artifact) in scenario.artifacts.iter().enumerate() {
        match artifact.kind {
            Kind::Record(_) => grounded.push(Instance {
                artifact: index,
                rule: Rule::Record,
                premises: Vec::new(),
            }),
            Kind::Materialized(_) | Kind::Computed(_) => {
                let mut premises = Vec::new();
                for (relation, source, target) in &view.edges {
                    if *relation == RelationKind::DerivedFrom && *target == artifact.id {
                        premises.push(
                            index_of(scenario, source)
                                .map_err(|reason| Outcome::Incomplete { reason })?,
                        );
                    }
                }
                premises.sort_unstable();
                premises.dedup();
                if variant == Variant::DropFirstPremise && !premises.is_empty() {
                    premises.remove(0);
                }
                grounded.push(Instance {
                    artifact: index,
                    rule: Rule::Derived,
                    premises,
                });
            }
            Kind::Resolution => {
                return Err(Outcome::Unsupported {
                    reason: fragment::Exclusion::Resolution.label(),
                });
            }
        }
        if grounded.len() > limits.max_instances {
            return Err(Outcome::Exhausted {
                attempted: grounded.len(),
            });
        }
    }
    Ok(grounded)
}

fn holds(
    scenario: &Scenario,
    view: &View,
    grounded: &[Instance],
    variant: Variant,
    limits: Limits,
) -> Result<(BTreeMap<usize, usize>, usize), Outcome> {
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    let mut fired = 0;
    for round in 0..limits.max_rounds {
        let mut fired_this_round = false;
        for (slot, instance) in grounded.iter().enumerate() {
            if held.contains_key(&instance.artifact) {
                continue;
            }
            let artifact = &scenario.artifacts[instance.artifact];
            let satisfied = match instance.rule {
                Rule::Record => {
                    let id = artifact.id;
                    if variant == Variant::IgnoreRetraction {
                        view.present.contains(id) || view.retracted.contains(id)
                    } else {
                        view.present.contains(id)
                    }
                }
                Rule::Derived => {
                    if instance.premises.is_empty() {
                        false
                    } else if variant == Variant::ExistentialInput {
                        instance
                            .premises
                            .iter()
                            .any(|premise| held.contains_key(premise))
                    } else {
                        instance
                            .premises
                            .iter()
                            .all(|premise| held.contains_key(premise))
                    }
                }
            };
            if satisfied {
                held.insert(instance.artifact, slot);
                fired += 1;
                fired_this_round = true;
            }
        }
        if !fired_this_round {
            return Ok((held, fired));
        }
        if round + 1 == limits.max_rounds {
            return Err(Outcome::Exhausted {
                attempted: round + 1,
            });
        }
    }
    unreachable!("the loop returns on the last round")
}

/// Evaluate one checkpoint of `scenario` under `binding`.
#[must_use]
pub fn evaluate(
    scenario: &Scenario,
    checkpoint: &str,
    binding: &Binding<'_>,
    variant: Variant,
) -> Outcome {
    if let Err(mismatch) = binding.check(scenario, checkpoint) {
        return Outcome::Error {
            reason: mismatch.label(),
        };
    }
    if let Err(exclusion) = fragment::classify(scenario) {
        return Outcome::Unsupported {
            reason: exclusion.label(),
        };
    }
    let Ok(view) = view(scenario, checkpoint) else {
        return Outcome::Incomplete { reason: "history" };
    };
    let grounded = match instances(scenario, &view, variant, binding.limits) {
        Ok(grounded) => grounded,
        Err(outcome) => return outcome,
    };
    let (held, fired) = match holds(scenario, &view, &grounded, variant, binding.limits) {
        Ok(result) => result,
        Err(outcome) => return outcome,
    };
    let mut verdicts = Vec::with_capacity(scenario.queries.len());
    for query in scenario.queries {
        let holders: Vec<&'static str> = scenario
            .artifacts
            .iter()
            .filter(|artifact| artifact.key == query.key)
            .filter(|artifact| {
                held.keys().any(|index| {
                    scenario.artifacts[*index].id == artifact.id
                        && scenario.artifacts[*index].key == query.key
                })
            })
            .map(|artifact| artifact.id)
            .collect();
        let values: BTreeSet<&'static str> = holders
            .iter()
            .filter_map(|id| {
                scenario
                    .artifacts
                    .iter()
                    .find(|artifact| artifact.id == *id)
                    .and_then(|artifact| artifact.kind.stated_value())
            })
            .collect();
        let answer = match values.len() {
            0 => Answer::Unknown,
            1 => Answer::Value(values.iter().next().copied().unwrap_or("")),
            _ => Answer::Conflicting(values.into_iter().collect()),
        };
        // The derivation is the closure below the holders, as gold publishes
        // it: every node the answer passes through, with its rule's premises.
        let mut closure: BTreeSet<usize> = BTreeSet::new();
        let mut pending: Vec<usize> = Vec::new();
        for id in &holders {
            match index_of(scenario, id) {
                Ok(index) => pending.push(index),
                Err(reason) => return Outcome::Incomplete { reason },
            }
        }
        while let Some(index) = pending.pop() {
            if !closure.insert(index) {
                continue;
            }
            if let Some(slot) = held.get(&index) {
                pending.extend(grounded[*slot].premises.iter().copied());
            }
        }
        let mut derivation = Vec::new();
        let mut truncated = false;
        for index in closure {
            let Some(slot) = held.get(&index) else {
                continue;
            };
            let instance = &grounded[*slot];
            let mut premises: Vec<&'static str> = instance
                .premises
                .iter()
                .map(|premise| scenario.artifacts[*premise].id)
                .collect();
            if variant == Variant::ForgetPremise && premises.len() > 1 {
                premises.remove(0);
            }
            derivation.push(Witness {
                artifact: scenario.artifacts[index].id,
                value: scenario.artifacts[index].kind.stated_value().unwrap_or(""),
                rule: instance.rule.label(),
                premises,
            });
            if derivation.len() >= binding.limits.max_explanation {
                truncated = true;
                break;
            }
        }
        verdicts.push(Verdict {
            query: query.name,
            answer,
            holders,
            derivation,
            truncated_explanation: truncated,
        });
    }
    Outcome::Complete {
        verdicts,
        fired,
        tuples: held.len(),
    }
}
