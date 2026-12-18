mod support;

use neural_stream_memory_ir_derived_state_eval::diagnosis::{FailureClass, Frontier, Node};
use neural_stream_memory_ir_derived_state_eval::fixture::{Artifact, Event, Scenario};
use neural_stream_memory_ir_derived_state_eval::pack;
use neural_stream_memory_ir_derived_state_eval::report::{DiagnosisCounts, Gathering, Maintenance};
use support::{
    checkpoint, evaluate, link, materialized, query, record, report, scenario, Family,
    RelationKind, TestResult,
};

const fn at(artifact: &'static str, class: FailureClass) -> Frontier {
    Frontier {
        node: Node::Artifact(artifact),
        class,
    }
}

#[test]
fn an_incomplete_context_is_ungathered_until_the_input_is_unretrievable() -> TestResult {
    // The commute question asks for episodes only, so it never gathers the
    // office record its derivation needs.
    let asked = evaluate(
        &pack::SUPERSESSION_GATHER,
        Maintenance::Unplanned,
        Gathering::Asked,
    )?;
    assert_eq!(
        report(&asked, "hired", "commute").frontier,
        [at("office", FailureClass::Ungathered)]
    );
    assert_eq!(
        report(&asked, "moved", "commute").frontier,
        [at("office-move", FailureClass::Ungathered)]
    );
    // Without planning, the restored office stays superseded: asking for it
    // directly fails as well.
    assert_eq!(
        report(&asked, "move-cancelled", "commute").frontier,
        [at("office", FailureClass::Unretrievable)]
    );
    let rebuilt = evaluate(
        &pack::SUPERSESSION_GATHER,
        Maintenance::Rebuild,
        Gathering::Asked,
    )?;
    assert_eq!(
        report(&rebuilt, "move-cancelled", "commute").frontier,
        [at("office", FailureClass::Ungathered)]
    );
    // Gathering along the derivation closes the context.
    let gathered = evaluate(
        &pack::SUPERSESSION_GATHER,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(gathered.diagnosis(), DiagnosisCounts::default());
    Ok(())
}

#[test]
fn a_withheld_claim_with_gathered_support_is_unretrievable() -> TestResult {
    let gathered = evaluate(
        &pack::SUPPORTS_TAINT,
        Maintenance::Withhold,
        Gathering::Derivation,
    )?;
    for query in ["fan", "room"] {
        assert_eq!(
            report(&gathered, "recalibrated", query).frontier,
            [at("warm", FailureClass::Unretrievable)],
            "{query}"
        );
    }
    // Asked for its own family only, the claim's question never gathers the
    // reading, so the frontier moves down to it.
    let asked = evaluate(
        &pack::SUPPORTS_TAINT,
        Maintenance::Withhold,
        Gathering::Asked,
    )?;
    assert_eq!(
        report(&asked, "recalibrated", "fan").frontier,
        [at("sensor-b", FailureClass::Ungathered)]
    );
    Ok(())
}

#[test]
fn an_unconsulted_resolution_leaves_its_new_claim_unretrievable() -> TestResult {
    // The unplanned baseline never reconsiders the slot, and nothing
    // re-evaluates the newly supported claim, so it is the claim that cannot
    // be returned.
    let unplanned = evaluate(
        &pack::SUPPORT_EDGE_IMPLICIT,
        Maintenance::Unplanned,
        Gathering::Derivation,
    )?;
    assert_eq!(
        report(&unplanned, "linked", "slot").frontier,
        [at("proposal-11", FailureClass::Unretrievable)]
    );
    let rebuilt = evaluate(
        &pack::SUPPORT_EDGE_IMPLICIT,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(rebuilt.diagnosis(), DiagnosisCounts::default());
    Ok(())
}

// The settlement waits for one support. The payment that supplies it arrives
// with an edge and no retraction, so retraction-rooted planning never rebuilds
// the stored settlement, although both of its inputs are gathered.
const LATE_SUPPORT: Scenario = scenario(
    &[
        record("invoice", "invoice.amount", "120", Family::Evidence),
        record("payment", "payment.amount", "120", Family::Evidence),
        Artifact {
            minimum_support: 1,
            ..materialized("settled", "order.settled", "yes")
        },
    ],
    &[
        checkpoint(
            "opened",
            &[
                Event::Introduce("invoice"),
                link("invoice", "settled", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint(
            "paid",
            &[
                Event::Introduce("payment"),
                link("payment", "settled", RelationKind::Supports),
            ],
        ),
    ],
    &[query("settlement", "order.settled")],
);

#[test]
fn a_stale_state_over_gathered_inputs_is_misderived() -> TestResult {
    let rebuilt = evaluate(&LATE_SUPPORT, Maintenance::Rebuild, Gathering::Derivation)?;
    assert_eq!(
        report(&rebuilt, "paid", "settlement").frontier,
        [at("settled", FailureClass::Misderived)]
    );
    let everything = evaluate(
        &LATE_SUPPORT,
        Maintenance::RebuildEveryChange,
        Gathering::Derivation,
    )?;
    assert_eq!(everything.diagnosis(), DiagnosisCounts::default());
    Ok(())
}

#[test]
fn a_stale_answer_without_a_gold_derivation_is_misderived_at_the_query() -> TestResult {
    let unplanned = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Unplanned,
        Gathering::Derivation,
    )?;
    assert_eq!(
        report(&unplanned, "chargeback", "shipment").frontier,
        [Frontier {
            node: Node::Query,
            class: FailureClass::Misderived,
        }]
    );
    let rebuilt = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(rebuilt.diagnosis(), DiagnosisCounts::default());
    Ok(())
}
