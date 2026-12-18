//! Compare the independent evaluator with the gold baseline at every
//! checkpoint, and report disagreements, unsupported fixtures and cost.

use crate::evaluator::{evaluate, Binding, Outcome, Variant};
use crate::fragment;
use neural_stream_memory_ir_derived_state_eval::fixture::Scenario;
use neural_stream_memory_ir_derived_state_eval::gold;
use std::collections::BTreeSet;

/// Whether one compared item matched.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Agreement {
    /// Both evaluators produced the same item.
    Match,
    /// They differ; the label names what.
    Differ(&'static str),
}

impl Agreement {
    /// Whether this row agrees.
    #[must_use]
    pub fn is_match(self) -> bool {
        matches!(self, Self::Match)
    }
}

/// One query at one checkpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// Checkpoint name.
    pub checkpoint: &'static str,
    /// Query name.
    pub query: &'static str,
    /// Answer agreement.
    pub answer: Agreement,
    /// Holders agreement.
    pub holders: Agreement,
    /// Derivation agreement.
    pub derivation: Agreement,
    /// Derivation nodes the independent evaluator reported.
    pub nodes: usize,
    /// Whether its explanation was truncated.
    pub truncated: bool,
}

impl Row {
    /// Whether every compared item matched.
    #[must_use]
    pub fn is_match(&self) -> bool {
        self.answer.is_match() && self.holders.is_match() && self.derivation.is_match()
    }
}

/// One fixture's comparison.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Report {
    /// Fixture name.
    pub fixture: &'static str,
    /// Why the fixture is outside the fragment, if it is.
    pub exclusion: Option<&'static str>,
    /// One row per compared query and checkpoint.
    pub rows: Vec<Row>,
    /// Ground instances the independent evaluator fired, summed.
    pub fired: usize,
    /// Facts it derived, summed.
    pub tuples: usize,
    /// Explanation nodes it reported, summed.
    pub nodes: usize,
    /// Runs that were not `Complete`.
    pub not_complete: Vec<&'static str>,
}

impl Report {
    /// Rows that disagree.
    #[must_use]
    pub fn disagreements(&self) -> usize {
        self.rows.iter().filter(|row| !row.is_match()).count() + self.not_complete.len()
    }

    /// Whether the fixture was compared at all.
    #[must_use]
    pub fn is_compared(&self) -> bool {
        self.exclusion.is_none()
    }
}

fn binding<'a>(scenario: &Scenario, checkpoint: &'a str) -> Binding<'a> {
    Binding {
        fixture: scenario.name,
        checkpoint,
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: crate::evaluator::Limits::FROZEN,
    }
}

/// Cross-check one fixture with one evaluator variant.
pub fn crosscheck(scenario: &Scenario, variant: Variant) -> Report {
    let mut report = Report {
        fixture: scenario.name,
        exclusion: None,
        rows: Vec::new(),
        fired: 0,
        tuples: 0,
        nodes: 0,
        not_complete: Vec::new(),
    };
    // A fixture outside the fragment is reported from its own declaration, not
    // from a baseline run: an unsupported fixture is never answered.
    if let Err(exclusion) = fragment::classify(scenario) {
        report.exclusion = Some(exclusion.label());
        return report;
    }
    let baseline = match gold::recompute(scenario) {
        Ok(baseline) => baseline,
        Err(_) => {
            report.not_complete.push("baseline-error");
            Vec::new()
        }
    };
    for step in scenario.checkpoints {
        let checkpoint = step.name;
        let outcome = evaluate(
            scenario,
            checkpoint,
            &binding(scenario, checkpoint),
            variant,
        );
        let (verdicts, fired, tuples) = match outcome {
            Outcome::Complete {
                verdicts,
                fired,
                tuples,
            } => (verdicts, fired, tuples),
            Outcome::Unsupported { reason } => {
                report.exclusion = Some(reason);
                return report;
            }
            Outcome::Incomplete { reason } => {
                report.not_complete.push(reason);
                continue;
            }
            Outcome::Exhausted { .. } => {
                report.not_complete.push("exhausted");
                continue;
            }
            Outcome::Error { reason } => {
                report.not_complete.push(reason);
                continue;
            }
        };
        let Some(expected_checkpoint) = baseline
            .iter()
            .find(|expected| expected.checkpoint == step.name)
        else {
            if !report.not_complete.contains(&"baseline-error") {
                report.not_complete.push("baseline-error");
            }
            continue;
        };
        report.fired += fired;
        report.tuples += tuples;
        for verdict in verdicts {
            let expected = expected_checkpoint
                .queries
                .iter()
                .find(|query| query.query == verdict.query);
            let Some(expected) = expected else {
                report.rows.push(Row {
                    checkpoint,
                    query: verdict.query,
                    answer: Agreement::Differ("no-baseline-row"),
                    holders: Agreement::Differ("no-baseline-row"),
                    derivation: Agreement::Differ("no-baseline-row"),
                    nodes: verdict.derivation.len(),
                    truncated: verdict.truncated_explanation,
                });
                continue;
            };
            let mut holders = verdict.holders.clone();
            holders.sort_unstable();
            let mut expected_holders = expected.holders.clone();
            expected_holders.sort_unstable();
            let observed: BTreeSet<(&str, &str, Vec<&str>)> = verdict
                .derivation
                .iter()
                .map(|node| (node.artifact, node.value, node.premises.clone()))
                .collect();
            let baseline_nodes: BTreeSet<(&str, &str, Vec<&str>)> = expected
                .derivation
                .iter()
                .map(|node| {
                    let mut inputs = node.inputs.clone();
                    inputs.sort_unstable();
                    (node.artifact, node.value, inputs)
                })
                .collect();
            report.nodes += verdict.derivation.len();
            report.rows.push(Row {
                checkpoint,
                query: verdict.query,
                answer: if verdict.answer == expected.answer {
                    Agreement::Match
                } else {
                    Agreement::Differ("answer")
                },
                holders: if holders == expected_holders {
                    Agreement::Match
                } else {
                    Agreement::Differ("holders")
                },
                derivation: if observed == baseline_nodes {
                    Agreement::Match
                } else {
                    Agreement::Differ("derivation")
                },
                nodes: verdict.derivation.len(),
                truncated: verdict.truncated_explanation,
            });
        }
    }
    report
}

/// Every disagreement label of a report, for failure messages.
#[must_use]
pub fn labels(report: &Report) -> Vec<String> {
    let mut labels: Vec<String> = report
        .rows
        .iter()
        .filter(|row| !row.is_match())
        .map(|row| {
            format!(
                "{}/{}: answer={:?} holders={:?} derivation={:?}",
                row.checkpoint, row.query, row.answer, row.holders, row.derivation
            )
        })
        .collect();
    labels.extend(
        report
            .not_complete
            .iter()
            .map(|reason| format!("not-complete: {reason}")),
    );
    labels
}
