//! How the system under test applies Memory IR outcomes, observed through its
//! answers and reported closures.

mod support;

use neural_stream_memory_ir_derived_state_eval::fixture::{Artifact, Event, Query, Scenario};
use neural_stream_memory_ir_derived_state_eval::gold::Answer;
use neural_stream_memory_ir_derived_state_eval::report::{Gathering, Maintenance};
use neural_stream_memory_ir_derived_state_eval::Error;
use neural_stream_memory_ir_planner_core::InvalidationOutcome;
use support::{
    answers, checkpoint, claim, evaluate, link, materialized, query, record, resolution, scenario,
    Family, RelationKind, TestResult,
};

// A successor that does not hold (it lacks its required support) does not
// supersede the version it names.
const UNSUPPORTED_SUCCESSOR: Scenario = scenario(
    &[
        record("v1", "price", "10", Family::Episode),
        claim("v2", "price", "12", 1),
    ],
    &[
        checkpoint("listed", &[Event::Introduce("v1")]),
        checkpoint(
            "proposed",
            &[
                Event::Introduce("v2"),
                link("v2", "v1", RelationKind::Supersedes),
            ],
        ),
    ],
    &[query("price", "price")],
);

#[test]
fn only_a_holding_record_supersedes() -> TestResult {
    let evaluation = evaluate(
        &UNSUPPORTED_SUCCESSOR,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(
        answers(&evaluation, "price"),
        [Answer::Value("10"), Answer::Value("10")]
    );
    Ok(())
}

// The winning proposal keeps two of its three supports when one is
// retracted, so the gold slot never changes.
const RESOLVED: Scenario = scenario(
    &[
        record("a", "a", "seen", Family::Evidence),
        record("b", "b", "seen", Family::Evidence),
        record("c", "c", "seen", Family::Evidence),
        record("d", "d", "seen", Family::Evidence),
        claim("winner", "proposal", "10:00", 1),
        claim("loser", "proposal", "11:00", 1),
        resolution("slot", "slot"),
    ],
    &[
        checkpoint(
            "resolved",
            &[
                Event::Introduce("a"),
                Event::Introduce("b"),
                Event::Introduce("c"),
                Event::Introduce("d"),
                Event::Introduce("winner"),
                Event::Introduce("loser"),
                link("a", "winner", RelationKind::Supports),
                link("b", "winner", RelationKind::Supports),
                link("c", "winner", RelationKind::Supports),
                link("d", "loser", RelationKind::Supports),
                link("winner", "slot", RelationKind::DerivedFrom),
                link("loser", "slot", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint("retracted", &[Event::Retract("a")]),
        checkpoint("quiet", &[]),
    ],
    &[query("slot", "slot")],
);

#[test]
fn a_withheld_resolution_stays_withheld_until_rebuilt() -> TestResult {
    let withheld = evaluate(&RESOLVED, Maintenance::Withhold, Gathering::Derivation)?;
    assert_eq!(
        answers(&withheld, "slot"),
        [Answer::Value("10:00"), Answer::Unknown, Answer::Unknown]
    );
    // Rebuilding decides the conflict again, from the two supports left.
    let rebuilt = evaluate(&RESOLVED, Maintenance::Rebuild, Gathering::Derivation)?;
    assert_eq!(
        answers(&rebuilt, "slot"),
        [
            Answer::Value("10:00"),
            Answer::Value("10:00"),
            Answer::Value("10:00"),
        ]
    );
    Ok(())
}

// Both inputs of two stored states are retracted at once. The first root
// reaches `stored` through support and `stored-b` through derivation; the
// second root the other way round.
const TWO_ROOTS: Scenario = scenario(
    &[
        record("supporter", "supporter", "seen", Family::Evidence),
        record("input", "input", "seen", Family::Evidence),
        Artifact {
            minimum_support: 1,
            ..materialized("stored", "stored", "yes")
        },
        Artifact {
            minimum_support: 1,
            ..materialized("stored-b", "stored-b", "yes")
        },
    ],
    &[
        checkpoint(
            "built",
            &[
                Event::Introduce("supporter"),
                Event::Introduce("input"),
                link("supporter", "stored", RelationKind::Supports),
                link("input", "stored", RelationKind::DerivedFrom),
                link("supporter", "stored-b", RelationKind::DerivedFrom),
                link("input", "stored-b", RelationKind::Supports),
            ],
        ),
        checkpoint(
            "withdrawn",
            &[Event::Retract("supporter"), Event::Retract("input")],
        ),
    ],
    &[query("stored", "stored")],
);

#[test]
fn the_reported_closure_keeps_the_strongest_outcome_over_every_root() -> TestResult {
    let evaluation = evaluate(&TWO_ROOTS, Maintenance::Rebuild, Gathering::Derivation)?;
    assert_eq!(
        evaluation.checkpoints[1].closure,
        [
            ("stored", InvalidationOutcome::Disable),
            ("stored-b", InvalidationOutcome::Disable),
        ]
    );
    Ok(())
}

// Superseding one of the winner's two supports leaves a tie, which the
// conflict policy must see as lost support rather than admitted evidence.
const SUPERSEDED_SUPPORT: Scenario = scenario(
    &[
        record("a", "a", "seen", Family::Evidence),
        record("b", "b", "seen", Family::Evidence),
        record("c", "c", "seen", Family::Evidence),
        record("a-corrected", "a", "unseen", Family::Evidence),
        claim("winner", "proposal", "10:00", 1),
        claim("loser", "proposal", "11:00", 1),
        resolution("slot", "slot"),
    ],
    &[
        checkpoint(
            "resolved",
            &[
                Event::Introduce("a"),
                Event::Introduce("b"),
                Event::Introduce("c"),
                Event::Introduce("winner"),
                Event::Introduce("loser"),
                link("a", "winner", RelationKind::Supports),
                link("b", "winner", RelationKind::Supports),
                link("c", "loser", RelationKind::Supports),
                link("winner", "slot", RelationKind::DerivedFrom),
                link("loser", "slot", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint(
            "corrected",
            &[
                Event::Introduce("a-corrected"),
                link("a-corrected", "a", RelationKind::Supersedes),
            ],
        ),
    ],
    &[query("slot", "slot")],
);

#[test]
fn the_conflict_policy_admits_only_active_support() -> TestResult {
    let evaluation = evaluate(
        &SUPERSEDED_SUPPORT,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(
        answers(&evaluation, "slot"),
        [Answer::Value("10:00"), Answer::Unknown]
    );
    Ok(())
}

// A winner supported by a and b, a loser by c, and two more claims that each
// share one of the winner's supports.
const CLAIMS: [Artifact; 9] = [
    record("a", "a", "seen", Family::Evidence),
    record("b", "b", "seen", Family::Evidence),
    record("c", "c", "seen", Family::Evidence),
    record("veto", "veto", "seen", Family::Evidence),
    record("fix", "fix", "seen", Family::Evidence),
    claim("winner", "proposal", "10:00", 1),
    claim("loser", "proposal", "11:00", 1),
    claim("left", "proposal", "12:00", 1),
    resolution("slot", "slot"),
];
const INTRODUCED: [Event; 7] = [
    Event::Introduce("a"),
    Event::Introduce("b"),
    Event::Introduce("c"),
    Event::Introduce("winner"),
    Event::Introduce("loser"),
    link("a", "winner", RelationKind::Supports),
    link("b", "winner", RelationKind::Supports),
];
const RESOLVED_PAIR: [Event; 3] = [
    link("c", "loser", RelationKind::Supports),
    link("winner", "slot", RelationKind::DerivedFrom),
    link("loser", "slot", RelationKind::DerivedFrom),
];
const SLOT_QUERY: &[Query] = &[query("slot", "slot")];

fn slot_answers(scenario: &Scenario, maintenance: Maintenance) -> Result<Vec<Answer>, Error> {
    Ok(answers(
        &evaluate(scenario, maintenance, Gathering::Derivation)?,
        "slot",
    ))
}

#[test]
fn the_conflict_policy_sees_withdrawn_and_contradicted_claims() -> TestResult {
    // A holding contradiction is a counterexample that vetoes the winner.
    const CONTRADICTED: Scenario = scenario(
        &CLAIMS,
        &[checkpoint(
            "resolved",
            &[
                INTRODUCED[0],
                INTRODUCED[1],
                INTRODUCED[2],
                INTRODUCED[3],
                INTRODUCED[4],
                INTRODUCED[5],
                INTRODUCED[6],
                RESOLVED_PAIR[0],
                RESOLVED_PAIR[1],
                RESOLVED_PAIR[2],
                Event::Introduce("veto"),
                link("veto", "winner", RelationKind::Contradicts),
            ],
        )],
        SLOT_QUERY,
    );
    // A superseded winner is no longer current, so the resolution reopens.
    const SUPERSEDED: Scenario = scenario(
        &CLAIMS,
        &[
            checkpoint(
                "resolved",
                &[
                    INTRODUCED[0],
                    INTRODUCED[1],
                    INTRODUCED[2],
                    INTRODUCED[3],
                    INTRODUCED[4],
                    INTRODUCED[5],
                    INTRODUCED[6],
                    RESOLVED_PAIR[0],
                    RESOLVED_PAIR[1],
                    RESOLVED_PAIR[2],
                ],
            ),
            checkpoint(
                "fixed",
                &[
                    Event::Introduce("fix"),
                    link("fix", "winner", RelationKind::Supersedes),
                ],
            ),
        ],
        SLOT_QUERY,
    );
    // A retracted winner leaves the conflict even though its supports still
    // support other claims: the remaining two tie.
    const RETRACTED: Scenario = scenario(
        &CLAIMS,
        &[
            checkpoint(
                "resolved",
                &[
                    INTRODUCED[0],
                    INTRODUCED[1],
                    INTRODUCED[3],
                    INTRODUCED[4],
                    Event::Introduce("left"),
                    INTRODUCED[5],
                    INTRODUCED[6],
                    link("a", "left", RelationKind::Supports),
                    link("b", "loser", RelationKind::Supports),
                    RESOLVED_PAIR[1],
                    RESOLVED_PAIR[2],
                    link("left", "slot", RelationKind::DerivedFrom),
                ],
            ),
            checkpoint("withdrawn", &[Event::Retract("winner")]),
        ],
        SLOT_QUERY,
    );
    for maintenance in [Maintenance::Rebuild, Maintenance::RebuildEveryChange] {
        assert_eq!(
            slot_answers(&CONTRADICTED, maintenance)?,
            [Answer::Value("11:00")],
            "{maintenance:?}"
        );
        assert_eq!(
            slot_answers(&SUPERSEDED, maintenance)?,
            [Answer::Value("10:00"), Answer::Value("11:00")],
            "{maintenance:?}"
        );
        assert_eq!(
            slot_answers(&RETRACTED, maintenance)?,
            [Answer::Value("10:00"), Answer::Unknown],
            "{maintenance:?}"
        );
    }
    Ok(())
}

// A contradiction that arrives after the resolution is additive: no input of
// the resolution is withdrawn. Current policy vetoes the selected claim, so
// the resolution reopens on its changed selection wherever the policy is
// consulted; the planner flags the slot only when rooted at the new record.
const LATER_CONTRADICTION: Scenario = scenario(
    &CLAIMS,
    &[
        checkpoint(
            "resolved",
            &[
                INTRODUCED[0],
                INTRODUCED[1],
                INTRODUCED[2],
                INTRODUCED[3],
                INTRODUCED[4],
                INTRODUCED[5],
                INTRODUCED[6],
                RESOLVED_PAIR[0],
                RESOLVED_PAIR[1],
                RESOLVED_PAIR[2],
            ],
        ),
        checkpoint(
            "contradicted",
            &[
                Event::Introduce("veto"),
                link("veto", "winner", RelationKind::Contradicts),
            ],
        ),
    ],
    SLOT_QUERY,
);

#[test]
fn a_later_contradiction_of_the_selected_claim_reopens_it() -> TestResult {
    let gold = support::gold(&LATER_CONTRADICTION, "contradicted", "slot")?;
    assert_eq!(gold.answer, Answer::Value("11:00"));
    let everything = evaluate(
        &LATER_CONTRADICTION,
        Maintenance::RebuildEveryChange,
        Gathering::Derivation,
    )?;
    assert_eq!(
        everything.checkpoints[1].closure,
        [
            ("winner", InvalidationOutcome::Reevaluate),
            ("slot", InvalidationOutcome::Disable),
        ]
    );
    assert_eq!(
        slot_answers(&LATER_CONTRADICTION, Maintenance::Unplanned)?,
        [Answer::Value("10:00"), Answer::Value("10:00")]
    );
    for maintenance in [
        Maintenance::Withhold,
        Maintenance::Rebuild,
        Maintenance::RebuildEveryChange,
    ] {
        assert_eq!(
            slot_answers(&LATER_CONTRADICTION, maintenance)?,
            [Answer::Value("10:00"), Answer::Value("11:00")],
            "{maintenance:?}"
        );
    }
    Ok(())
}

// A successor retracted in the checkpoint that introduced it never held, so it
// supersedes nothing.
const STILLBORN: Scenario = scenario(
    &[
        record("v1", "price", "10", Family::Episode),
        record("v2", "price", "12", Family::Episode),
    ],
    &[
        checkpoint("listed", &[Event::Introduce("v1")]),
        checkpoint(
            "withdrawn-at-once",
            &[
                Event::Introduce("v2"),
                link("v2", "v1", RelationKind::Supersedes),
                Event::Retract("v2"),
            ],
        ),
    ],
    &[query("price", "price")],
);

#[test]
fn a_record_retracted_where_it_was_introduced_stays_retracted() -> TestResult {
    for maintenance in [Maintenance::Unplanned, Maintenance::Rebuild] {
        let evaluation = evaluate(&STILLBORN, maintenance, Gathering::Derivation)?;
        assert_eq!(
            answers(&evaluation, "price"),
            [Answer::Value("10"), Answer::Value("10")],
            "{maintenance:?}"
        );
    }
    Ok(())
}

// Two of the winner's three support edges are withdrawn, with no record
// retracted: the slot is now tied.
const UNLINKED: Scenario = scenario(
    &[
        record("a", "a", "seen", Family::Evidence),
        record("b", "b", "seen", Family::Evidence),
        record("c", "c", "seen", Family::Evidence),
        record("d", "d", "seen", Family::Evidence),
        claim("winner", "proposal", "10:00", 1),
        claim("loser", "proposal", "11:00", 1),
        resolution("slot", "slot"),
    ],
    &[
        checkpoint(
            "resolved",
            &[
                Event::Introduce("a"),
                Event::Introduce("b"),
                Event::Introduce("c"),
                Event::Introduce("d"),
                Event::Introduce("winner"),
                Event::Introduce("loser"),
                link("a", "winner", RelationKind::Supports),
                link("b", "winner", RelationKind::Supports),
                link("c", "winner", RelationKind::Supports),
                link("d", "loser", RelationKind::Supports),
                link("winner", "slot", RelationKind::DerivedFrom),
                link("loser", "slot", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint(
            "unlinked",
            &[
                Event::Unlink(support::edge("a", "winner", RelationKind::Supports)),
                Event::Unlink(support::edge("b", "winner", RelationKind::Supports)),
            ],
        ),
    ],
    &[query("slot", "slot")],
);

#[test]
fn the_conflict_policy_sees_a_withdrawn_support_edge_the_planner_does_not() -> TestResult {
    // Rooted at retractions, the planner flags nothing; consulted at every
    // checkpoint, the policy finds its selected evidence gone and abstains.
    let rebuilt = evaluate(&UNLINKED, Maintenance::Rebuild, Gathering::Derivation)?;
    assert_eq!(rebuilt.checkpoints[1].closure, []);
    assert_eq!(
        answers(&rebuilt, "slot"),
        [Answer::Value("10:00"), Answer::Unknown]
    );
    let unplanned = evaluate(&UNLINKED, Maintenance::Unplanned, Gathering::Derivation)?;
    assert_eq!(
        answers(&unplanned, "slot"),
        [Answer::Value("10:00"), Answer::Value("10:00")]
    );
    Ok(())
}

// The withdrawn edge's source still supports another claim, so the policy,
// which looks evidence up across every claim, still finds it admitted and no
// input of the resolution is invalidated. Current policy now sees three claims
// with one support each and abstains, so the resolution reopens on its
// changed selection.
const UNLINKED_SHARED: Scenario = scenario(
    &[
        record("a", "a", "seen", Family::Evidence),
        record("b", "b", "seen", Family::Evidence),
        record("c", "c", "seen", Family::Evidence),
        claim("winner", "proposal", "10:00", 1),
        claim("loser", "proposal", "11:00", 1),
        claim("other", "proposal", "12:00", 1),
        resolution("slot", "slot"),
    ],
    &[
        checkpoint(
            "resolved",
            &[
                Event::Introduce("a"),
                Event::Introduce("b"),
                Event::Introduce("c"),
                Event::Introduce("winner"),
                Event::Introduce("loser"),
                Event::Introduce("other"),
                link("a", "winner", RelationKind::Supports),
                link("b", "winner", RelationKind::Supports),
                link("c", "loser", RelationKind::Supports),
                link("a", "other", RelationKind::Supports),
                link("winner", "slot", RelationKind::DerivedFrom),
                link("loser", "slot", RelationKind::DerivedFrom),
                link("other", "slot", RelationKind::DerivedFrom),
            ],
        ),
        checkpoint(
            "unlinked",
            &[Event::Unlink(support::edge(
                "a",
                "winner",
                RelationKind::Supports,
            ))],
        ),
    ],
    &[query("slot", "slot")],
);

#[test]
fn a_withdrawn_support_edge_whose_source_supports_another_claim_reopens_it() -> TestResult {
    let gold = support::gold(&UNLINKED_SHARED, "unlinked", "slot")?;
    assert_eq!(gold.answer, Answer::Unknown);
    assert_eq!(
        slot_answers(&UNLINKED_SHARED, Maintenance::Unplanned)?,
        [Answer::Value("10:00"), Answer::Value("10:00")]
    );
    for maintenance in [
        Maintenance::Withhold,
        Maintenance::Rebuild,
        Maintenance::RebuildEveryChange,
    ] {
        assert_eq!(
            slot_answers(&UNLINKED_SHARED, maintenance)?,
            [Answer::Value("10:00"), Answer::Unknown],
            "{maintenance:?}"
        );
    }
    Ok(())
}
