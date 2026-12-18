//! Acceptance tests for the independent positive-fragment cross-check (#5).

use crate::compare::{crosscheck, labels, Report};
use crate::corpus;
use crate::evaluator::{Binding, Limits, Outcome, Variant};
use crate::fragment;
use neural_stream_memory_ir_derived_state_eval::fixture::Scenario;
use neural_stream_memory_ir_derived_state_eval::gold;

/// Assert every supported fixture agrees, and report the coverage.
fn assert_agreement(fixtures: &[&Scenario]) -> Vec<Report> {
    let mut reports = Vec::new();
    for scenario in fixtures {
        let report = crosscheck(scenario, Variant::Honest);
        assert!(
            report.is_compared(),
            "{} was classified outside the fragment: {:?}",
            report.fixture,
            report.exclusion
        );
        assert!(
            !report.rows.is_empty(),
            "{} compared no query",
            report.fixture
        );
        assert_eq!(
            report.disagreements(),
            0,
            "{} disagrees with gold: {:?}",
            report.fixture,
            labels(&report)
        );
        reports.push(report);
    }
    reports
}

#[test]
fn the_fragment_is_frozen() {
    let text = fragment::definition();
    assert_eq!(
        fragment::digest(&text),
        fragment::FROZEN_DIGEST,
        "the fragment definition changed; update FROZEN_DIGEST deliberately"
    );
    assert!(text.contains("not retracted(X)"));
    assert!(text.contains("holds(P) for every P"));
}

#[test]
fn every_supported_fixture_agrees_with_gold() {
    let reports = assert_agreement(&corpus::SUPPORTED);
    // The fixture pack's own scenarios, classified rather than assumed.
    let mut supported_pack = 0;
    let mut unsupported_pack = 0;
    for scenario in corpus::pack_fixtures() {
        let report = crosscheck(scenario, Variant::Honest);
        if report.is_compared() {
            supported_pack += 1;
            assert_eq!(
                report.disagreements(),
                0,
                "{} disagrees with gold: {:?}",
                report.fixture,
                labels(&report)
            );
        } else {
            unsupported_pack += 1;
            assert!(
                report.exclusion.is_some(),
                "{} has no exclusion",
                report.fixture
            );
        }
    }
    assert_eq!(
        (supported_pack, unsupported_pack),
        (1, 3),
        "the pack's coverage moved: {} corpus fixtures compared",
        reports.len()
    );
}

#[test]
fn unsupported_fixtures_are_reported_never_answered() {
    for (scenario, expected) in corpus::UNSUPPORTED {
        let report = crosscheck(scenario, Variant::Honest);
        assert_eq!(report.exclusion, Some(expected), "{}", scenario.name);
        assert!(report.rows.is_empty(), "{} produced rows", scenario.name);
    }
    // A fixture whose semantics are outside the fragment never becomes a
    // successful empty result at the evaluator's own boundary either.
    let binding = Binding {
        fixture: corpus::THRESHOLD.name,
        checkpoint: "supported",
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: Limits::FROZEN,
    };
    assert!(matches!(
        crate::evaluator::evaluate(&corpus::THRESHOLD, "supported", &binding, Variant::Honest),
        Outcome::Unsupported { .. }
    ));
}

#[test]
fn an_existential_input_evaluator_is_detected() {
    let honest = crosscheck(&corpus::MISSING_PREMISE, Variant::Honest);
    assert_eq!(honest.disagreements(), 0);
    let mutant = crosscheck(&corpus::MISSING_PREMISE, Variant::ExistentialInput);
    assert!(
        mutant.disagreements() > 0,
        "an existential-input evaluator agreed with gold"
    );
    let honest_answers: Vec<_> = honest.rows.iter().map(|row| row.answer).collect();
    let mutant_answers: Vec<_> = mutant.rows.iter().map(|row| row.answer).collect();
    assert_ne!(honest_answers, mutant_answers);
}

#[test]
fn a_dropped_premise_or_ignored_retraction_is_detected() {
    for variant in [Variant::ForgetPremise, Variant::DropFirstPremise] {
        let report = crosscheck(&corpus::DIAMOND, variant);
        assert!(report.disagreements() > 0, "{variant:?} agreed on diamond");
    }
    let report = crosscheck(&corpus::MISSING_PREMISE, Variant::IgnoreRetraction);
    assert!(
        report.disagreements() > 0,
        "an evaluator that ignores retraction agreed with gold"
    );
}

#[test]
fn wrong_bindings_are_refused() {
    let scenario = &corpus::CHAIN;
    let frozen = Binding {
        fixture: scenario.name,
        checkpoint: "linked",
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: Limits::FROZEN,
    };
    let cases = [
        (
            Binding {
                fixture: "diamond",
                ..frozen
            },
            "binding.fixture",
        ),
        (
            Binding {
                checkpoint: "retracted",
                ..frozen
            },
            "binding.checkpoint",
        ),
        (
            Binding {
                fact_schema: "memory-ir.derived-state-fixture.v2",
                ..frozen
            },
            "binding.fact-schema",
        ),
        (
            Binding {
                rule_revision: "positive-fragment.v0",
                ..frozen
            },
            "binding.rule-revision",
        ),
        (
            Binding {
                semantics: "naive-fixpoint.v0",
                ..frozen
            },
            "binding.semantics",
        ),
    ];
    for (binding, label) in cases {
        assert_eq!(
            crate::evaluator::evaluate(scenario, "linked", &binding, Variant::Honest),
            Outcome::Error { reason: label }
        );
    }
}

#[test]
fn incomplete_input_and_exhaustion_are_explicit() {
    let incomplete = crosscheck(&corpus::INCOMPLETE_UNLINK, Variant::Honest);
    assert!(
        incomplete.not_complete.contains(&"history"),
        "an unrecorded unlink was not reported: {:?}",
        incomplete.not_complete
    );
    assert!(incomplete.rows.is_empty(), "incomplete input produced rows");
    let binding = Binding {
        fixture: corpus::CHAIN.name,
        checkpoint: "linked",
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: Limits {
            max_instances: 1,
            ..Limits::FROZEN
        },
    };
    assert!(matches!(
        crate::evaluator::evaluate(&corpus::CHAIN, "linked", &binding, Variant::Honest),
        Outcome::Exhausted { .. }
    ));
}

#[test]
fn withdrawal_and_unlink_withdraw_conclusions() {
    let gold = gold::recompute(&corpus::WITHDRAWAL).expect("gold");
    let answers: Vec<String> = gold
        .iter()
        .map(|checkpoint| format!("{:?}", checkpoint.queries[0].answer))
        .collect();
    assert_eq!(
        answers,
        ["Value(\"8\")", "Unknown", "Value(\"8\")", "Unknown"],
        "withdrawal or unlink did not move the answer as declared"
    );
    let report = crosscheck(&corpus::WITHDRAWAL, Variant::Honest);
    assert_eq!(report.disagreements(), 0, "{:?}", labels(&report));
    assert_eq!(report.rows.len(), 4);
}

#[test]
fn independent_event_order_keeps_answers() {
    let first = crosscheck(&corpus::REORDER_A, Variant::Honest);
    let second = crosscheck(&corpus::REORDER_B, Variant::Honest);
    assert_eq!(first.disagreements(), 0, "{:?}", labels(&first));
    assert_eq!(second.disagreements(), 0, "{:?}", labels(&second));
    let answers = |report: &Report| -> Vec<String> {
        report
            .rows
            .iter()
            .map(|row| format!("{}:{:?}", row.query, row.answer))
            .collect()
    };
    assert_eq!(answers(&first), answers(&second));
}

#[test]
fn derivation_references_stay_inside_the_snapshot() {
    let report = crosscheck(&corpus::DIAMOND, Variant::Honest);
    assert_eq!(report.disagreements(), 0, "{:?}", labels(&report));
    let ids: Vec<&str> = corpus::DIAMOND
        .artifacts
        .iter()
        .map(|item| item.id)
        .collect();
    let binding = Binding {
        fixture: corpus::DIAMOND.name,
        checkpoint: "linked",
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: Limits::FROZEN,
    };
    let Outcome::Complete { verdicts, .. } =
        crate::evaluator::evaluate(&corpus::DIAMOND, "linked", &binding, Variant::Honest)
    else {
        panic!("diamond did not evaluate");
    };
    for verdict in verdicts {
        for node in &verdict.derivation {
            assert!(ids.contains(&node.artifact), "{}", node.artifact);
            for premise in &node.premises {
                assert!(ids.contains(premise), "{premise}");
            }
        }
    }
}

#[test]
fn cost_and_conclusion() {
    let reports = assert_agreement(&corpus::SUPPORTED);
    let fired: usize = reports.iter().map(|report| report.fired).sum();
    let tuples: usize = reports.iter().map(|report| report.tuples).sum();
    let nodes: usize = reports.iter().map(|report| report.nodes).sum();
    let artifacts: usize = corpus::SUPPORTED
        .iter()
        .map(|scenario| scenario.artifacts.len() * scenario.checkpoints.len())
        .sum();
    let comparisons: usize = reports.iter().map(|report| report.rows.len()).sum();
    // Frozen decision rule: keep the independent evaluator as a test-only
    // cross-check when it agrees everywhere, fires no more rule instances than
    // twice the artifacts it reads, and explains every compared answer.
    let keeps = reports.iter().all(|report| report.disagreements() == 0)
        && fired <= 2 * artifacts
        && nodes > 0
        && comparisons
            == reports
                .iter()
                .map(|report| report.rows.len())
                .sum::<usize>();
    assert!(
        keeps,
        "conclusion: revise (fired {fired}, tuples {tuples}, nodes {nodes}, \
         artifacts {artifacts}, comparisons {comparisons})"
    );
    // The numbers the README records.
    assert!(fired > 0 && tuples > 0 && nodes >= comparisons / 2);
    eprintln!(
        "crosscheck: fixtures={} fired={fired} tuples={tuples} nodes={nodes} \
         artifacts={artifacts} comparisons={comparisons}",
        reports.len()
    );
}

#[test]
fn a_truncated_explanation_is_still_a_completed_answer() {
    let binding = Binding {
        fixture: corpus::DIAMOND.name,
        checkpoint: "linked",
        fact_schema: fragment::FACT_SCHEMA,
        rule_revision: fragment::RULE_REVISION,
        semantics: fragment::SEMANTICS_REVISION,
        limits: Limits {
            max_explanation: 1,
            ..Limits::FROZEN
        },
    };
    let outcome = crate::evaluator::evaluate(&corpus::DIAMOND, "linked", &binding, Variant::Honest);
    let Outcome::Complete { verdicts, .. } = outcome else {
        panic!("a truncated explanation must stay a completed answer");
    };
    assert!(
        verdicts[0].truncated_explanation,
        "the limit was not reported"
    );
    assert_eq!(verdicts[0].derivation.len(), 1);
    assert!(verdicts[0].answer.contains("1"), "the answer still stands");
}
