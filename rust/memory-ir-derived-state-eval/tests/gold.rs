mod support;

use neural_stream_memory_ir_derived_state_eval::fixture::{
    Artifact, Checkpoint, Event, Query, Scenario,
};
use neural_stream_memory_ir_derived_state_eval::gold::{recompute, Answer, Change, DerivationNode};
use neural_stream_memory_ir_derived_state_eval::pack;
use neural_stream_memory_ir_derived_state_eval::Error;
use support::{
    checkpoint, claim, computed, edge, link, materialized, query, record, resolution, scenario,
    Family, RelationKind, TestResult,
};

fn trajectory(
    scenario: &Scenario,
) -> Result<Vec<(&'static str, &'static str, Answer, Change)>, Error> {
    Ok(recompute(scenario)?
        .into_iter()
        .flat_map(|checkpoint| {
            checkpoint.queries.into_iter().map(move |query| {
                (
                    checkpoint.checkpoint,
                    query.query,
                    query.answer,
                    query.change,
                )
            })
        })
        .collect())
}

fn answers(scenario: &Scenario, query: &str) -> Result<Vec<Answer>, Error> {
    Ok(trajectory(scenario)?
        .into_iter()
        .filter(|(_, name, _, _)| *name == query)
        .map(|(_, _, answer, _)| answer)
        .collect())
}

#[test]
fn pack_gold_follows_every_checkpoint() -> TestResult {
    use Answer::{Unknown, Value};
    use Change::{Explicit, Implicit, Initial, Unchanged};
    assert_eq!(
        trajectory(&pack::DERIVED_FROM_DISABLE)?,
        [
            ("opened", "shipment", Value("released"), Initial),
            ("opened", "settlement", Value("yes"), Initial),
            ("opened", "invoice", Value("120"), Initial),
            ("chargeback", "shipment", Unknown, Implicit),
            ("chargeback", "settlement", Unknown, Implicit),
            ("chargeback", "invoice", Value("120"), Unchanged),
            ("hold", "shipment", Value("held"), Explicit),
            ("hold", "settlement", Unknown, Unchanged),
            ("hold", "invoice", Value("120"), Unchanged),
        ]
    );
    assert_eq!(
        trajectory(&pack::SUPPORTS_TAINT)?,
        [
            ("readings", "fan", Value("on"), Initial),
            ("readings", "room", Value("warm"), Initial),
            ("recalibrated", "fan", Value("on"), Unchanged),
            ("recalibrated", "room", Value("warm"), Unchanged),
            ("offline", "fan", Unknown, Implicit),
            ("offline", "room", Unknown, Implicit),
        ]
    );
    assert_eq!(
        trajectory(&pack::SUPPORT_EDGE_IMPLICIT)?,
        [
            ("proposed", "slot", Value("10:00"), Initial),
            ("linked", "slot", Value("11:00"), Implicit),
            ("withdrawn", "slot", Value("11:00"), Unchanged),
        ]
    );
    assert_eq!(
        trajectory(&pack::SUPERSESSION_GATHER)?,
        [
            ("hired", "commute", Value("paris"), Initial),
            ("hired", "office", Value("paris"), Initial),
            ("moved", "commute", Value("berlin"), Explicit),
            ("moved", "office", Value("berlin"), Explicit),
            ("move-cancelled", "commute", Value("paris"), Implicit),
            ("move-cancelled", "office", Value("paris"), Implicit),
        ]
    );
    Ok(())
}

#[test]
fn derivation_names_every_premise_down_to_the_records() -> TestResult {
    let gold = support::gold(&pack::DERIVED_FROM_DISABLE, "opened", "shipment")?;
    assert_eq!(gold.holders, ["shipment"]);
    assert_eq!(
        gold.derivation,
        [
            DerivationNode {
                artifact: "invoice",
                value: "120",
                inputs: vec![],
            },
            DerivationNode {
                artifact: "payment",
                value: "120",
                inputs: vec![],
            },
            DerivationNode {
                artifact: "settled",
                value: "yes",
                inputs: vec!["invoice", "payment"],
            },
            DerivationNode {
                artifact: "shipment",
                value: "released",
                inputs: vec!["settled"],
            },
        ]
    );
    assert_eq!(gold.support, ["invoice", "payment"]);
    assert_eq!(gold.witnesses, [vec!["invoice", "payment"]]);
    Ok(())
}

#[test]
fn witnesses_are_every_minimal_subset_of_the_support() -> TestResult {
    let both = support::gold(&pack::SUPPORTS_TAINT, "readings", "fan")?;
    assert_eq!(both.support, ["sensor-a", "sensor-b", "warm"]);
    assert_eq!(
        both.witnesses,
        [vec!["sensor-a", "warm"], vec!["sensor-b", "warm"]]
    );
    let one = support::gold(&pack::SUPPORTS_TAINT, "recalibrated", "fan")?;
    assert_eq!(one.support, ["sensor-b", "warm"]);
    assert_eq!(one.witnesses, [vec!["sensor-b", "warm"]]);
    let resolved = support::gold(&pack::SUPPORT_EDGE_IMPLICIT, "linked", "slot")?;
    assert_eq!(resolved.support, ["invite", "booking", "proposal-11"]);
    assert_eq!(
        resolved.witnesses,
        [
            vec!["invite", "proposal-11"],
            vec!["booking", "proposal-11"]
        ]
    );
    Ok(())
}

#[test]
fn unknown_answers_have_no_derivation_support_or_witness() -> TestResult {
    let gold = support::gold(&pack::DERIVED_FROM_DISABLE, "chargeback", "shipment")?;
    assert_eq!(gold.answer, Answer::Unknown);
    assert!(gold.holders.is_empty());
    assert!(gold.derivation.is_empty());
    assert!(gold.support.is_empty());
    assert!(gold.witnesses.is_empty());
    Ok(())
}

// A record introduced with the change makes it explicit only when it belongs to
// a witness and states the new answer: the new payment supplies the support
// the settlement waits for but states "120", and the audit note states "yes"
// but derives nothing.
const LATE_INPUT: Scenario = scenario(
    &[
        record("invoice", "invoice.amount", "120", Family::Evidence),
        record("payment", "payment.amount", "120", Family::Evidence),
        record("audit", "audit.note", "yes", Family::Evidence),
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
                Event::Introduce("audit"),
                link("payment", "settled", RelationKind::Supports),
            ],
        ),
    ],
    &[query("settlement", "order.settled")],
);

#[test]
fn a_change_is_explicit_only_through_a_witness_that_states_it() -> TestResult {
    assert_eq!(
        trajectory(&LATE_INPUT)?,
        [
            ("opened", "settlement", Answer::Unknown, Change::Initial),
            ("paid", "settlement", Answer::Value("yes"), Change::Implicit),
        ]
    );
    Ok(())
}

const CONTRADICTED: Scenario = scenario(
    &[
        record("reading", "valve.state", "open", Family::Episode),
        record("alarm", "alarm.state", "closed-valve", Family::Episode),
    ],
    &[
        checkpoint("read", &[Event::Introduce("reading")]),
        checkpoint(
            "alarmed",
            &[
                Event::Introduce("alarm"),
                link("alarm", "reading", RelationKind::Contradicts),
            ],
        ),
        checkpoint("cleared", &[Event::Retract("alarm")]),
    ],
    &[query("valve", "valve.state")],
);

#[test]
fn a_contradiction_defeats_only_while_its_source_holds() -> TestResult {
    assert_eq!(
        answers(&CONTRADICTED, "valve")?,
        [
            Answer::Value("open"),
            Answer::Unknown,
            Answer::Value("open")
        ]
    );
    Ok(())
}

const TIED: Scenario = scenario(
    &[
        record("note-a", "note.a", "10:00", Family::Evidence),
        record("note-b", "note.b", "11:00", Family::Evidence),
        record("note-c", "note.c", "11:00", Family::Evidence),
        claim("early", "proposal", "10:00", 1),
        claim("late", "proposal", "11:00", 1),
        resolution("slot", "slot"),
    ],
    &[
        checkpoint(
            "proposed",
            &[
                Event::Introduce("note-a"),
                Event::Introduce("note-b"),
                Event::Introduce("note-c"),
                Event::Introduce("early"),
                Event::Introduce("late"),
                link("note-a", "early", RelationKind::Supports),
                link("note-b", "late", RelationKind::Supports),
                link("early", "slot", RelationKind::DerivedFrom),
                link("late", "slot", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint(
            "seconded",
            &[link("note-c", "late", RelationKind::Supports)],
        ),
    ],
    &[query("slot", "slot")],
);

#[test]
fn a_resolution_selects_only_a_strictly_greatest_support() -> TestResult {
    assert_eq!(
        answers(&TIED, "slot")?,
        [Answer::Unknown, Answer::Value("11:00")]
    );
    Ok(())
}

// The first two claims tie before the third outscores both.
const TIE_BROKEN: Scenario = scenario(
    &[
        record("note-a", "note.a", "seen", Family::Evidence),
        record("note-b", "note.b", "seen", Family::Evidence),
        record("note-c", "note.c", "seen", Family::Evidence),
        record("note-d", "note.d", "seen", Family::Evidence),
        claim("first", "proposal", "09:00", 1),
        claim("second", "proposal", "10:00", 1),
        claim("third", "proposal", "11:00", 1),
        resolution("slot", "slot"),
    ],
    &[checkpoint(
        "proposed",
        &[
            Event::Introduce("note-a"),
            Event::Introduce("note-b"),
            Event::Introduce("note-c"),
            Event::Introduce("note-d"),
            Event::Introduce("first"),
            Event::Introduce("second"),
            Event::Introduce("third"),
            link("note-a", "first", RelationKind::Supports),
            link("note-b", "second", RelationKind::Supports),
            link("note-c", "third", RelationKind::Supports),
            link("note-d", "third", RelationKind::Supports),
            link("first", "slot", RelationKind::DerivedFrom),
            link("second", "slot", RelationKind::DerivedFrom),
            link("third", "slot", RelationKind::DerivedFrom),
        ],
    )],
    &[query("slot", "slot")],
);

#[test]
fn a_greater_support_breaks_an_earlier_tie() -> TestResult {
    assert_eq!(answers(&TIE_BROKEN, "slot")?, [Answer::Value("11:00")]);
    Ok(())
}

const UNNEEDED_SUPPORT: Scenario = scenario(
    &[
        record("aside", "aside.text", "also", Family::Episode),
        record("note", "note.text", "hello", Family::Episode),
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("aside"),
            Event::Introduce("note"),
            link("aside", "note", RelationKind::Supports),
        ],
    )],
    &[query("note", "note.text")],
);

#[test]
fn a_support_the_artifact_does_not_require_is_not_in_its_support() -> TestResult {
    let gold = support::gold(&UNNEEDED_SUPPORT, "only", "note")?;
    assert_eq!(gold.support, ["note"]);
    assert_eq!(gold.witnesses, [vec!["note"]]);
    Ok(())
}

const UNGROUNDED: Scenario = scenario(
    &[
        record("seed", "seed.value", "1", Family::Episode),
        materialized("stored", "derived.value", "stored"),
        computed("computed", "derived.value", "computed"),
    ],
    &[checkpoint("only", &[Event::Introduce("seed")])],
    &[query("derived", "derived.value")],
);

#[test]
fn a_derived_state_without_inputs_never_holds() -> TestResult {
    assert_eq!(answers(&UNGROUNDED, "derived")?, [Answer::Unknown]);
    Ok(())
}

const SPLIT: Scenario = scenario(
    &[
        record("first", "status", "b", Family::Episode),
        record("second", "status", "a", Family::Episode),
    ],
    &[checkpoint(
        "both",
        &[Event::Introduce("first"), Event::Introduce("second")],
    )],
    &[query("status", "status")],
);

#[test]
fn several_holding_values_conflict_in_ascending_order() -> TestResult {
    assert_eq!(
        answers(&SPLIT, "status")?,
        [Answer::Conflicting(vec!["a", "b"])]
    );
    Ok(())
}

// A defeated derived state whose defeater is not a positive premise of the
// answer would hold in every subset of the support, so no minimal witness
// reproduces the gold answer. The harness refuses rather than report none.
const UNWITNESSABLE: Scenario = scenario(
    &[
        record("base", "status", "x", Family::Episode),
        record("veto", "veto.flag", "set", Family::Episode),
        materialized("shadow", "status", "y"),
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("base"),
            Event::Introduce("veto"),
            link("base", "shadow", RelationKind::DerivedFrom),
            link("veto", "shadow", RelationKind::Contradicts),
        ],
    )],
    &[query("status", "status")],
);

#[test]
fn an_answer_no_support_subset_derives_is_refused() {
    assert_eq!(
        recompute(&UNWITNESSABLE),
        Err(Error::NoWitness { query: "status" })
    );
}

// The order status needs one holding support, which the receipt gives once the
// status is stated. Without `shadow` the only witness is the receipt and the
// status, and the change is explicit.
const STATED: Scenario = scenario(
    &[
        record("receipt", "receipt.seen", "yes", Family::Evidence),
        record("void", "void.flag", "set", Family::Evidence),
        Artifact {
            minimum_support: 1,
            ..record("status", "order.status", "paid", Family::Episode)
        },
    ],
    &[
        checkpoint(
            "before",
            &[Event::Introduce("receipt"), Event::Introduce("void")],
        ),
        checkpoint(
            "stated",
            &[
                Event::Introduce("status"),
                link("receipt", "status", RelationKind::Supports),
            ],
        ),
    ],
    &[query("status", "order.status")],
);

// `STATED` plus a stored state with the queried key and the same value, derived
// from the receipt and defeated by `void`, so it never holds. With `void`
// absent it would hold and give the answer, but no witness may derive the
// answer through a state that does not hold.
const SHADOWED: Scenario = scenario(
    &[
        record("receipt", "receipt.seen", "yes", Family::Evidence),
        record("void", "void.flag", "set", Family::Evidence),
        Artifact {
            minimum_support: 1,
            ..record("status", "order.status", "paid", Family::Episode)
        },
        materialized("shadow", "order.status", "paid"),
    ],
    &[
        checkpoint(
            "before",
            &[
                Event::Introduce("receipt"),
                Event::Introduce("void"),
                link("receipt", "shadow", RelationKind::DerivedFrom),
                link("void", "shadow", RelationKind::Contradicts),
            ],
        ),
        checkpoint(
            "stated",
            &[
                Event::Introduce("status"),
                link("receipt", "status", RelationKind::Supports),
            ],
        ),
    ],
    &[query("status", "order.status")],
);

#[test]
fn an_answer_derived_only_through_a_defeated_state_is_refused() -> TestResult {
    let stated = support::gold(&STATED, "stated", "status")?;
    assert_eq!(stated.witnesses, [vec!["receipt", "status"]]);
    assert_eq!(
        trajectory(&STATED)?,
        [
            ("before", "status", Answer::Unknown, Change::Initial),
            ("stated", "status", Answer::Value("paid"), Change::Explicit),
        ]
    );
    assert_eq!(
        recompute(&SHADOWED),
        Err(Error::NoWitness { query: "status" })
    );
    Ok(())
}

/// A view that needs one holding support, given by the backup and by a detour
/// derived from the receipt. When `is_defeated`, `void` defeats the detour; it
/// is never in the support, so every subset with the receipt lets the detour
/// hold and support the view through a state the checkpoint does not hold.
fn detoured(is_defeated: bool) -> Scenario {
    const VIEWED: &[Query] = &[query("view", "order.status")];
    const ARTIFACTS: &[Artifact] = &[
        record("receipt", "receipt.seen", "yes", Family::Evidence),
        record("void", "void.flag", "set", Family::Evidence),
        record("backup", "backup.seen", "yes", Family::Evidence),
        materialized("detour", "detour.state", "on"),
        Artifact {
            minimum_support: 1,
            ..materialized("view", "order.status", "paid")
        },
    ];
    let mut events = vec![
        Event::Introduce("receipt"),
        Event::Introduce("void"),
        Event::Introduce("backup"),
        link("receipt", "detour", RelationKind::DerivedFrom),
        link("receipt", "view", RelationKind::DerivedFrom),
        link("detour", "view", RelationKind::Supports),
        link("backup", "view", RelationKind::Supports),
    ];
    if is_defeated {
        events.push(link("void", "detour", RelationKind::Contradicts));
    }
    let checkpoints: &'static [Checkpoint] = vec![Checkpoint {
        name: "only",
        events: events.leak(),
    }]
    .leak();
    scenario(ARTIFACTS, checkpoints, VIEWED)
}

#[test]
fn an_answer_derived_through_a_defeated_premise_is_refused() -> TestResult {
    let held = support::gold(&detoured(false), "only", "view")?;
    assert_eq!(held.support, ["receipt", "backup"]);
    assert_eq!(held.witnesses, [vec!["receipt"]]);
    assert_eq!(
        recompute(&detoured(true)),
        Err(Error::NoWitness { query: "view" })
    );
    Ok(())
}

// The slot selects the early proposal, two supports against one. The view
// derives from the slot and needs the late proposal's support. Without the
// early proposal the slot would select the late one and still let the view
// hold, but with another value than the slot holds.
const RESELECTED: Scenario = scenario(
    &[
        record("note-a", "note.a", "seen", Family::Evidence),
        record("note-b", "note.b", "seen", Family::Evidence),
        record("note-c", "note.c", "seen", Family::Evidence),
        claim("early", "proposal", "10:00", 1),
        claim("late", "proposal", "11:00", 1),
        resolution("slot", "slot"),
        Artifact {
            minimum_support: 1,
            ..materialized("view", "order.status", "booked")
        },
    ],
    &[checkpoint(
        "only",
        &[
            Event::Introduce("note-a"),
            Event::Introduce("note-b"),
            Event::Introduce("note-c"),
            Event::Introduce("early"),
            Event::Introduce("late"),
            link("note-a", "early", RelationKind::Supports),
            link("note-b", "early", RelationKind::Supports),
            link("note-c", "late", RelationKind::Supports),
            link("early", "slot", RelationKind::DerivedFrom),
            link("late", "slot", RelationKind::DerivedFrom),
            link("slot", "view", RelationKind::DerivedFrom),
            link("late", "view", RelationKind::Supports),
        ],
    )],
    &[query("view", "order.status")],
);

#[test]
fn a_witness_never_derives_through_a_state_with_another_value() -> TestResult {
    let gold = support::gold(&RESELECTED, "only", "view")?;
    assert_eq!(gold.answer, Answer::Value("booked"));
    assert_eq!(
        gold.support,
        ["note-a", "note-b", "note-c", "early", "late"]
    );
    assert_eq!(
        gold.witnesses,
        [vec!["note-a", "note-b", "note-c", "early", "late"]]
    );
    Ok(())
}

/// A claim needing one of `supports` holding readings: its support is the
/// claim plus every reading.
fn fan_in(supports: usize) -> Scenario {
    const CLAIMED: &[Query] = &[query("claim", "claimed")];
    let mut artifacts: Vec<Artifact> = (0..supports)
        .map(|position| {
            let id: &'static str = format!("reading-{position:02}").leak();
            record(id, id, "seen", Family::Evidence)
        })
        .collect();
    artifacts.push(claim("claim", "claimed", "yes", 1));
    let mut events: Vec<Event> = artifacts[..supports]
        .iter()
        .map(|artifact| Event::Introduce(artifact.id))
        .collect();
    events.push(Event::Introduce("claim"));
    events.extend(
        artifacts[..supports]
            .iter()
            .map(|artifact| Event::Link(edge(artifact.id, "claim", RelationKind::Supports))),
    );
    let checkpoints: &'static [Checkpoint] = vec![Checkpoint {
        name: "only",
        events: events.leak(),
    }]
    .leak();
    scenario(artifacts.leak(), checkpoints, CLAIMED)
}

#[test]
fn witness_enumeration_is_bounded_at_twelve_support_records() -> TestResult {
    let bounded = recompute(&fan_in(11))?;
    assert_eq!(bounded[0].queries[0].support.len(), 12);
    assert_eq!(bounded[0].queries[0].witnesses.len(), 11);
    assert_eq!(
        recompute(&fan_in(12)),
        Err(Error::SupportTooLarge { query: "claim" })
    );
    Ok(())
}
