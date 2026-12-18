mod support;

use neural_stream_memory_ir_derived_state_eval::fixture::{Event, Query, Scenario};
use neural_stream_memory_ir_derived_state_eval::pack;
use neural_stream_memory_ir_derived_state_eval::report::{Citation, Gathering, Maintenance};
use support::{
    checkpoint, claim, evaluate, link, ratio, record, report, scenario, Family, RelationKind,
    TestResult,
};

const fn citation(precision: (u32, u32), recall: (u32, u32)) -> Option<Citation> {
    Some(Citation {
        precision: ratio(precision.0, precision.1),
        recall: ratio(recall.0, recall.1),
    })
}

#[test]
fn a_stored_derived_state_cites_no_record_unless_its_inputs_are_gathered() -> TestResult {
    let asked = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Rebuild,
        Gathering::Asked,
    )?;
    let shipment = report(&asked, "opened", "shipment");
    assert!(shipment.is_correct());
    assert_eq!(shipment.citation, citation((0, 0), (0, 2)));
    assert!(!shipment.is_witnessed());
    let gathered = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    let shipment = report(&gathered, "opened", "shipment");
    assert_eq!(shipment.citation, citation((2, 2), (2, 2)));
    assert!(shipment.is_witnessed());
    Ok(())
}

#[test]
fn a_distractor_lowers_precision_and_half_is_still_witnessed() -> TestResult {
    // The invoice question asks for evidence, which also returns the payment.
    let gathered = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    let invoice = report(&gathered, "opened", "invoice");
    assert_eq!(invoice.citation, citation((1, 2), (1, 1)));
    assert!(invoice.is_witnessed());
    // Every citation is in the support, and they cover exactly half of the
    // best witness.
    let asked = evaluate(
        &pack::SUPPORTS_TAINT,
        Maintenance::Rebuild,
        Gathering::Asked,
    )?;
    let room = report(&asked, "readings", "room");
    assert!(room.is_correct());
    assert_eq!(room.citation, citation((1, 1), (1, 2)));
    assert!(room.is_witnessed());
    Ok(())
}

// Gathering follows the provenance the query returns, so it adds what a
// recorded edge reaches and no other record of the same family: the slot
// gathers its claims and the earlier claim's e-mail, not the invite and
// booking that support nothing yet; the later claim, still a candidate, is
// gathered but not cited. Once linked, the invite and booking support the
// later claim, now re-evaluated and active, and the losing claim and its
// e-mail still come along through the slot's edges.
#[test]
fn gathering_adds_only_what_returned_edges_reach() -> TestResult {
    let resolved = evaluate(
        &pack::SUPPORT_EDGE_IMPLICIT,
        Maintenance::RebuildEveryChange,
        Gathering::Derivation,
    )?;
    let proposed = report(&resolved, "proposed", "slot");
    assert_eq!(proposed.citation, citation((2, 2), (2, 2)));
    let linked = report(&resolved, "linked", "slot");
    assert_eq!(linked.citation, citation((3, 5), (2, 2)));
    Ok(())
}

#[test]
fn an_unknown_gold_answer_carries_no_citation() -> TestResult {
    let gathered = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    let shipment = report(&gathered, "chargeback", "shipment");
    assert!(shipment.is_correct());
    assert_eq!(shipment.citation, None);
    assert!(!shipment.is_witnessed());
    Ok(())
}

#[test]
fn at_least_half_needs_a_non_empty_total() {
    assert!(!ratio(0, 0).is_at_least_half());
    assert!(ratio(1, 2).is_at_least_half());
    assert!(!ratio(1, 3).is_at_least_half());
}

#[test]
fn at_least_half_needs_no_more_hits_than_cases() {
    assert!(ratio(2, 2).is_at_least_half());
    assert!(!ratio(3, 2).is_at_least_half());
    assert!(!ratio(5, 1).is_at_least_half());
    assert!(!ratio(u32::MAX, 1).is_at_least_half());
}

// The note answers alone, beside three episode records it does not need.
const DISTRACTED: Scenario = scenario(
    &[
        record("note", "note.text", "hello", Family::Episode),
        record("x", "x", "seen", Family::Episode),
        record("y", "y", "seen", Family::Episode),
        record("z", "z", "seen", Family::Episode),
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("note"),
            Event::Introduce("x"),
            Event::Introduce("y"),
            Event::Introduce("z"),
        ],
    )],
    &[support::query("note", "note.text")],
);

// A stored summary of three records, one of them an episode.
const SUMMARIZED: Scenario = scenario(
    &[
        record("first", "first", "seen", Family::Episode),
        record("second", "second", "seen", Family::Evidence),
        record("third", "third", "seen", Family::Evidence),
        support::materialized("summary", "summary", "all-seen"),
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("first"),
            Event::Introduce("second"),
            Event::Introduce("third"),
            link("first", "summary", RelationKind::DerivedFrom),
            link("second", "summary", RelationKind::DerivedFrom),
            link("third", "summary", RelationKind::DerivedFrom),
        ],
    )],
    &[support::query("summary", "summary")],
);

#[test]
fn witnessed_needs_half_of_both_precision_and_recall() -> TestResult {
    let distracted = evaluate(&DISTRACTED, Maintenance::Rebuild, Gathering::Asked)?;
    let note = report(&distracted, "only", "note");
    assert!(note.is_correct());
    assert_eq!(note.citation, citation((1, 4), (1, 1)));
    assert!(!note.is_witnessed());
    let summarized = evaluate(&SUMMARIZED, Maintenance::Rebuild, Gathering::Asked)?;
    let summary = report(&summarized, "only", "summary");
    assert!(summary.is_correct());
    assert_eq!(summary.citation, citation((1, 1), (1, 3)));
    assert!(!summary.is_witnessed());
    Ok(())
}

// The claim's question asks for claims and evidence, so it gathers the
// evidence reading but not the episode reading. The best-covered witness is
// the second one the support enumerates.
const SPLIT_SUPPORT: Scenario = scenario(
    &[
        claim("claim", "claimed", "yes", 1),
        record("episode", "episode.reading", "seen", Family::Episode),
        record("evidence", "evidence.reading", "seen", Family::Evidence),
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("claim"),
            Event::Introduce("episode"),
            Event::Introduce("evidence"),
            link("episode", "claim", RelationKind::Supports),
            link("evidence", "claim", RelationKind::Supports),
        ],
    )],
    &[Query {
        name: "claim",
        key: "claimed",
        families: &[Family::CandidateClaim, Family::Evidence],
    }],
);

#[test]
fn recall_scores_the_best_covered_witness() -> TestResult {
    let gold = support::gold(&SPLIT_SUPPORT, "only", "claim")?;
    assert_eq!(
        gold.witnesses,
        [vec!["claim", "episode"], vec!["claim", "evidence"]]
    );
    let asked = evaluate(&SPLIT_SUPPORT, Maintenance::Rebuild, Gathering::Asked)?;
    assert_eq!(
        report(&asked, "only", "claim").citation,
        citation((2, 2), (2, 2))
    );
    Ok(())
}
