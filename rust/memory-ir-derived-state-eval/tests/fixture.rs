mod support;

use neural_stream_memory_ir_derived_state_eval::fixture::{
    Artifact, Checkpoint, Edge, Event, Kind, Query, Scenario,
};
use neural_stream_memory_ir_derived_state_eval::gold::recompute;
use neural_stream_memory_ir_derived_state_eval::Error;
use support::{
    checkpoint, claim, computed, edge, link, materialized, query, record, resolution, scenario,
    EdgeProvenance, Family, RelationKind,
};

const NOTE: Artifact = record("note", "note.text", "hello", Family::Episode);
const OTHER: Artifact = record("other", "other.text", "world", Family::Episode);
const INTRODUCED: &[Checkpoint] = &[checkpoint("only", &[Event::Introduce("note")])];
const ASKED: &[Query] = &[query("note", "note.text")];

fn refusal(scenario: &Scenario) -> Option<Error> {
    recompute(scenario).err()
}

#[test]
fn an_empty_scenario_is_refused() {
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, &[])),
        Some(Error::EmptyScenario)
    );
    assert_eq!(
        refusal(&scenario(&[NOTE], &[], ASKED)),
        Some(Error::EmptyScenario)
    );
    assert_eq!(
        refusal(&scenario(&[], INTRODUCED, ASKED)),
        Some(Error::EmptyScenario)
    );
}

#[test]
fn the_artifact_bound_is_inclusive() {
    // 256 copies pass the bound and are then refused as duplicates; 257 are
    // refused by the bound itself.
    static AT_BOUND: [Artifact; 256] = [NOTE; 256];
    static OVER_BOUND: [Artifact; 257] = [NOTE; 257];
    assert_eq!(
        refusal(&scenario(&AT_BOUND, INTRODUCED, ASKED)),
        Some(Error::Duplicate { name: "note" })
    );
    assert_eq!(
        refusal(&scenario(&OVER_BOUND, INTRODUCED, ASKED)),
        Some(Error::TooLarge {
            resource: "artifacts"
        })
    );
}

fn names(prefix: &str, count: usize) -> Vec<&'static str> {
    (0..count)
        .map(|position| -> &'static str { format!("{prefix}-{position}").leak() })
        .collect()
}

fn empty_checkpoints(count: usize) -> &'static [Checkpoint] {
    names("checkpoint", count)
        .into_iter()
        .map(|name| checkpoint(name, &[]))
        .collect::<Vec<_>>()
        .leak()
}

fn note_queries(count: usize) -> &'static [Query] {
    names("query", count)
        .into_iter()
        .map(|name| query(name, "note.text"))
        .collect::<Vec<_>>()
        .leak()
}

/// One checkpoint of `count` valid events: two introductions, then an edge
/// linked and unlinked in turn.
fn busy_checkpoint(count: usize) -> &'static [Checkpoint] {
    let toggled = edge("note", "other", RelationKind::Supports);
    let mut events = vec![Event::Introduce("note"), Event::Introduce("other")];
    events.extend((2..count).map(|position| {
        if position % 2 == 0 {
            Event::Link(toggled)
        } else {
            Event::Unlink(toggled)
        }
    }));
    vec![checkpoint("busy", events.leak())].leak()
}

#[test]
fn the_checkpoint_query_and_event_bounds_are_inclusive() -> Result<(), Error> {
    recompute(&scenario(&[NOTE], empty_checkpoints(64), ASKED))?;
    assert_eq!(
        refusal(&scenario(&[NOTE], empty_checkpoints(65), ASKED)),
        Some(Error::TooLarge {
            resource: "checkpoints"
        })
    );
    recompute(&scenario(&[NOTE], INTRODUCED, note_queries(64)))?;
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, note_queries(65))),
        Some(Error::TooLarge {
            resource: "queries"
        })
    );
    recompute(&scenario(&[NOTE, OTHER], busy_checkpoint(1_024), ASKED))?;
    assert_eq!(
        refusal(&scenario(&[NOTE, OTHER], busy_checkpoint(1_025), ASKED)),
        Some(Error::TooLarge { resource: "events" })
    );
    Ok(())
}

#[test]
fn names_keys_and_values_must_be_non_empty() {
    let cases: [(Artifact, &str); 3] = [
        (
            record("", "note.text", "hello", Family::Episode),
            "artifact.id",
        ),
        (record("note", "", "hello", Family::Episode), "artifact.key"),
        (
            record("note", "note.text", "", Family::Episode),
            "artifact.value",
        ),
    ];
    for (artifact, field) in cases {
        let artifacts: &'static [Artifact] = vec![artifact].leak();
        assert_eq!(
            refusal(&scenario(artifacts, INTRODUCED, ASKED)),
            Some(Error::EmptyText { field }),
            "{field}"
        );
    }
    const UNNAMED: &[Checkpoint] = &[checkpoint("", &[])];
    assert_eq!(
        refusal(&scenario(&[NOTE], UNNAMED, ASKED)),
        Some(Error::EmptyText {
            field: "checkpoint.name"
        })
    );
    for (asked, field) in [
        (query("", "note.text"), "query.name"),
        (query("note", ""), "query.key"),
    ] {
        let queries: &'static [Query] = vec![asked].leak();
        assert_eq!(
            refusal(&scenario(&[NOTE], INTRODUCED, queries)),
            Some(Error::EmptyText { field }),
            "{field}"
        );
    }
    const NAMELESS: Scenario = Scenario {
        name: "",
        ..scenario(&[NOTE], INTRODUCED, ASKED)
    };
    assert_eq!(
        refusal(&NAMELESS),
        Some(Error::EmptyText {
            field: "scenario.name"
        })
    );
}

#[test]
fn repeated_names_and_families_are_refused() {
    const TWICE: &[Query] = &[query("twice", "note.text"), query("twice", "note.text")];
    const SAME: &[Checkpoint] = &[checkpoint("same", &[]), checkpoint("same", &[])];
    const REPEATED_FAMILY: &[Query] = &[Query {
        name: "repeated",
        key: "note.text",
        families: &[Family::Episode, Family::Episode],
    }];
    assert_eq!(
        refusal(&scenario(&[NOTE, NOTE], INTRODUCED, ASKED)),
        Some(Error::Duplicate { name: "note" })
    );
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, TWICE)),
        Some(Error::Duplicate { name: "twice" })
    );
    assert_eq!(
        refusal(&scenario(&[NOTE], SAME, ASKED)),
        Some(Error::Duplicate { name: "same" })
    );
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, REPEATED_FAMILY)),
        Some(Error::Duplicate { name: "repeated" })
    );
}

#[test]
fn queries_need_a_known_key_and_a_family() {
    const LOST: &[Query] = &[query("lost", "absent.key")];
    const UNASKED: &[Query] = &[Query {
        name: "unasked",
        key: "note.text",
        families: &[],
    }];
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, LOST)),
        Some(Error::Unknown { name: "absent.key" })
    );
    assert_eq!(
        refusal(&scenario(&[NOTE], INTRODUCED, UNASKED)),
        Some(Error::EmptyFamilies { query: "unasked" })
    );
}

#[test]
fn record_events_follow_the_record_lifecycle() {
    const STORED: Artifact = materialized("stored", "note.text", "derived");
    const CASES: [(&[Event], Error); 5] = [
        (
            &[Event::Introduce("ghost")],
            Error::Unknown { name: "ghost" },
        ),
        (
            &[Event::Introduce("stored")],
            Error::NotARecord { artifact: "stored" },
        ),
        (
            &[Event::Introduce("note"), Event::Introduce("note")],
            Error::RecordLifecycle { artifact: "note" },
        ),
        (
            &[Event::Retract("note")],
            Error::RecordLifecycle { artifact: "note" },
        ),
        (
            &[
                Event::Introduce("note"),
                Event::Retract("note"),
                Event::Retract("note"),
            ],
            Error::RecordLifecycle { artifact: "note" },
        ),
    ];
    for (events, expected) in CASES {
        let checkpoints: &'static [Checkpoint] = vec![checkpoint("only", events)].leak();
        assert_eq!(
            refusal(&scenario(&[NOTE, STORED], checkpoints, ASKED)),
            Some(expected.clone()),
            "{expected:?}"
        );
    }
}

#[test]
fn edge_events_follow_the_edge_lifecycle() {
    const INFERRED: Edge = Edge {
        provenance: EdgeProvenance::Inferred,
        ..edge("note", "other", RelationKind::Supports)
    };
    const REFUSED: Error = Error::EdgeLifecycle {
        source: "note",
        target: "other",
    };
    const CASES: [(&[Event], Error); 5] = [
        // A self-loop.
        (
            &[
                Event::Introduce("note"),
                link("note", "note", RelationKind::Supports),
            ],
            Error::EdgeLifecycle {
                source: "note",
                target: "note",
            },
        ),
        // A record not yet introduced.
        (
            &[
                Event::Introduce("note"),
                link("note", "other", RelationKind::Supports),
            ],
            REFUSED,
        ),
        // The same source, target, and relation under another provenance.
        (
            &[
                Event::Introduce("note"),
                Event::Introduce("other"),
                link("note", "other", RelationKind::Supports),
                Event::Link(INFERRED),
            ],
            REFUSED,
        ),
        // An edge never linked.
        (
            &[
                Event::Introduce("note"),
                Event::Introduce("other"),
                Event::Unlink(edge("note", "other", RelationKind::Supports)),
            ],
            REFUSED,
        ),
        // An unlink must name the exact edge.
        (
            &[
                Event::Introduce("note"),
                Event::Introduce("other"),
                link("note", "other", RelationKind::Supports),
                Event::Unlink(INFERRED),
            ],
            REFUSED,
        ),
    ];
    for (events, expected) in CASES {
        let checkpoints: &'static [Checkpoint] = vec![checkpoint("only", events)].leak();
        assert_eq!(
            refusal(&scenario(&[NOTE, OTHER], checkpoints, ASKED)),
            Some(expected.clone()),
            "{expected:?}"
        );
    }
}

#[test]
fn a_cycle_is_refused_at_its_checkpoint() {
    const LOOPED: Scenario = scenario(
        &[
            NOTE,
            materialized("left", "left", "l"),
            materialized("right", "right", "r"),
        ],
        &[
            checkpoint("first", &[Event::Introduce("note")]),
            checkpoint(
                "looped",
                &[
                    link("left", "right", RelationKind::DerivedFrom),
                    link("right", "left", RelationKind::DerivedFrom),
                ],
            ),
        ],
        ASKED,
    );
    assert_eq!(
        refusal(&LOOPED),
        Some(Error::Cycle {
            checkpoint: "looped"
        })
    );
}

#[test]
fn a_computed_state_may_feed_only_computed_states() -> Result<(), Error> {
    const ARTIFACTS: &[Artifact] = &[
        NOTE,
        computed("inner", "inner", "i"),
        computed("outer", "outer", "o"),
        materialized("stored", "stored", "s"),
    ];
    const CHAINED: Scenario = scenario(
        ARTIFACTS,
        &[checkpoint(
            "only",
            &[
                Event::Introduce("note"),
                link("note", "inner", RelationKind::DerivedFrom),
                link("inner", "outer", RelationKind::DerivedFrom),
            ],
        )],
        ASKED,
    );
    const STORED: Scenario = scenario(
        ARTIFACTS,
        &[checkpoint(
            "only",
            &[link("inner", "stored", RelationKind::DerivedFrom)],
        )],
        ASKED,
    );
    recompute(&CHAINED)?;
    assert_eq!(
        refusal(&STORED),
        Some(Error::ComputedInput { artifact: "inner" })
    );
    Ok(())
}

const SLOT: Artifact = resolution("slot", "slot");
const CLAIMS: [Artifact; 8] = [
    record("evidence", "evidence", "seen", Family::Evidence),
    claim("early", "proposal", "10:00", 1),
    claim("late", "proposal", "11:00", 1),
    claim("strict", "proposal", "12:00", 2),
    claim("loose", "proposal", "13:00", 0),
    claim("looser", "proposal", "13:30", 0),
    // Supported like a claim, but stored under the evidence family.
    Artifact {
        minimum_support: 1,
        ..record("supported-evidence", "proposal", "14:00", Family::Evidence)
    },
    // A claim family, but a stored derived state rather than a record.
    Artifact {
        family: Family::CandidateClaim,
        minimum_support: 1,
        ..materialized("derived-claim", "proposal", "15:00")
    },
];
const CONFLICT: &[Artifact] = &[
    CLAIMS[0], CLAIMS[1], CLAIMS[2], CLAIMS[3], CLAIMS[4], CLAIMS[5], CLAIMS[6], CLAIMS[7], SLOT,
];
const EVIDENCE: Event = Event::Introduce("evidence");
const EARLY_CLAIM: Event = Event::Introduce("early");
const LATE_CLAIM: Event = Event::Introduce("late");
const STRICT_CLAIM: Event = Event::Introduce("strict");
const LOOSE_CLAIM: Event = Event::Introduce("loose");
const SUPPORTED_EVIDENCE: Event = Event::Introduce("supported-evidence");
const EARLY: Event = link("early", "slot", RelationKind::DerivedFrom);
const LATE: Event = link("late", "slot", RelationKind::DerivedFrom);
const RESOLVED: &[Event] = &[EVIDENCE, EARLY_CLAIM, LATE_CLAIM, STRICT_CLAIM, EARLY, LATE];
const SLOT_QUERY: &[Query] = &[query("slot", "slot")];

#[test]
fn a_resolution_meets_the_conflict_policy_preconditions() {
    const CASES: [&[Checkpoint]; 8] = [
        // One claim is not a conflict.
        &[checkpoint(
            "only",
            &[EVIDENCE, EARLY_CLAIM, LATE_CLAIM, STRICT_CLAIM, EARLY],
        )],
        // A supported evidence record is not a claim.
        &[checkpoint(
            "only",
            &[
                EARLY_CLAIM,
                SUPPORTED_EVIDENCE,
                EARLY,
                link("supported-evidence", "slot", RelationKind::DerivedFrom),
            ],
        )],
        // A stored derived state is not a claim record, whatever its family.
        &[checkpoint(
            "only",
            &[
                EARLY_CLAIM,
                EARLY,
                link("derived-claim", "slot", RelationKind::DerivedFrom),
            ],
        )],
        // Claims must share one minimum support.
        &[checkpoint(
            "only",
            &[
                EVIDENCE,
                EARLY_CLAIM,
                LATE_CLAIM,
                STRICT_CLAIM,
                EARLY,
                link("strict", "slot", RelationKind::DerivedFrom),
            ],
        )],
        // Claims that need no support cannot be decided by support.
        &[checkpoint(
            "only",
            &[
                LOOSE_CLAIM,
                Event::Introduce("looser"),
                link("loose", "slot", RelationKind::DerivedFrom),
                link("looser", "slot", RelationKind::DerivedFrom),
            ],
        )],
        // Only `DerivedFrom` edges enter a resolution.
        &[checkpoint(
            "only",
            &[
                EARLY_CLAIM,
                LATE_CLAIM,
                EARLY,
                LATE,
                link("early", "slot", RelationKind::Supports),
            ],
        )],
        // The claim set is fixed after the first checkpoint.
        &[
            checkpoint("first", RESOLVED),
            checkpoint(
                "later",
                &[Event::Unlink(edge(
                    "late",
                    "slot",
                    RelationKind::DerivedFrom,
                ))],
            ),
        ],
        &[
            checkpoint("first", RESOLVED),
            checkpoint(
                "later",
                &[link("strict", "slot", RelationKind::DerivedFrom)],
            ),
        ],
    ];
    for (position, checkpoints) in CASES.into_iter().enumerate() {
        assert_eq!(
            refusal(&scenario(CONFLICT, checkpoints, SLOT_QUERY)),
            Some(Error::Resolution { artifact: "slot" }),
            "case {position}"
        );
    }
}

#[test]
fn a_resolution_carries_no_support_requirement_of_its_own() -> Result<(), Error> {
    const VALID: &[Checkpoint] = &[checkpoint("only", RESOLVED)];
    const SUPPORTED_SLOT: &[Artifact] = &[
        CLAIMS[0],
        CLAIMS[1],
        CLAIMS[2],
        CLAIMS[3],
        Artifact {
            minimum_support: 1,
            ..SLOT
        },
    ];
    recompute(&scenario(CONFLICT, VALID, SLOT_QUERY))?;
    assert_eq!(
        refusal(&scenario(SUPPORTED_SLOT, VALID, SLOT_QUERY)),
        Some(Error::Resolution { artifact: "slot" })
    );
    Ok(())
}

/// A resolution over `count` claims, each supported by one shared reading.
fn crowded(count: usize) -> Scenario {
    const ASK_SLOT: &[Query] = &[query("slot", "slot")];
    let mut artifacts = vec![
        record("reading", "reading", "seen", Family::Evidence),
        resolution("slot", "slot"),
    ];
    let mut events = vec![Event::Introduce("reading")];
    for name in names("claim", count) {
        artifacts.push(claim(name, "proposal", name, 1));
        events.push(Event::Introduce(name));
        events.push(link("reading", name, RelationKind::Supports));
        events.push(link(name, "slot", RelationKind::DerivedFrom));
    }
    let checkpoints: &'static [Checkpoint] = vec![checkpoint("only", events.leak())].leak();
    scenario(artifacts.leak(), checkpoints, ASK_SLOT)
}

#[test]
fn a_resolution_holds_at_most_the_policy_claim_bound() -> Result<(), Error> {
    // Sixty-four tied claims pass both the harness and the conflict policy.
    let bounded = neural_stream_memory_ir_derived_state_eval::evaluate(
        &crowded(64),
        neural_stream_memory_ir_derived_state_eval::report::Settings::new(
            neural_stream_memory_ir_derived_state_eval::report::Maintenance::Rebuild,
            neural_stream_memory_ir_derived_state_eval::report::Gathering::Derivation,
        ),
    )?;
    assert!(bounded.checkpoints[0].queries[0].is_correct());
    assert_eq!(
        refusal(&crowded(65)),
        Some(Error::Resolution { artifact: "slot" })
    );
    Ok(())
}

/// Two claims needing `minimum` supports each and both supported by every one
/// of `readings`, so they tie and the gold answer needs no witness. Each of
/// `doubts` contradicts the first claim, and `crossed` makes the first reading
/// contradict it too.
fn evidenced(minimum: u16, readings: usize, doubts: usize, crossed: bool) -> Scenario {
    const ASK_SLOT: &[Query] = &[query("slot", "slot")];
    let mut artifacts = vec![
        claim("first", "proposal", "10:00", minimum),
        claim("second", "proposal", "11:00", minimum),
        resolution("slot", "slot"),
    ];
    let mut events = vec![
        Event::Introduce("first"),
        Event::Introduce("second"),
        link("first", "slot", RelationKind::DerivedFrom),
        link("second", "slot", RelationKind::DerivedFrom),
    ];
    for name in names("reading", readings) {
        artifacts.push(record(name, name, "seen", Family::Evidence));
        events.push(Event::Introduce(name));
        events.push(link(name, "first", RelationKind::Supports));
        events.push(link(name, "second", RelationKind::Supports));
    }
    for name in names("doubt", doubts) {
        artifacts.push(record(name, name, "seen", Family::Evidence));
        events.push(Event::Introduce(name));
        events.push(link(name, "first", RelationKind::Contradicts));
    }
    if crossed {
        events.push(link("reading-0", "first", RelationKind::Contradicts));
    }
    let checkpoints: &'static [Checkpoint] = vec![checkpoint("only", events.leak())].leak();
    scenario(artifacts.leak(), checkpoints, ASK_SLOT)
}

#[test]
fn claim_evidence_stays_within_the_conflict_policy_bounds() -> Result<(), Error> {
    let slot = Some(Error::Resolution { artifact: "slot" });
    let settings = neural_stream_memory_ir_derived_state_eval::report::Settings::new(
        neural_stream_memory_ir_derived_state_eval::report::Maintenance::Rebuild,
        neural_stream_memory_ir_derived_state_eval::report::Gathering::Derivation,
    );
    // A minimum support of 64, 64 supports, and 64 counterexamples are the
    // policy's own maxima.
    for (minimum, readings, doubts) in [(64, 0, 0), (1, 64, 0), (1, 0, 64)] {
        let evaluation = neural_stream_memory_ir_derived_state_eval::evaluate(
            &evidenced(minimum, readings, doubts, false),
            settings,
        )?;
        assert!(evaluation.checkpoints[0].queries[0].is_correct());
    }
    assert_eq!(refusal(&evidenced(65, 0, 0, false)), slot);
    assert_eq!(refusal(&evidenced(1, 65, 0, false)), slot);
    assert_eq!(refusal(&evidenced(1, 0, 65, false)), slot);
    // One source cannot both support and contradict a claim.
    assert_eq!(refusal(&evidenced(1, 1, 0, true)), slot);
    // That holds at every checkpoint, not only the first.
    const CROSSED_LATER: Scenario = scenario(
        &[
            claim("first", "proposal", "10:00", 1),
            claim("second", "proposal", "11:00", 1),
            resolution("slot", "slot"),
            record("reading", "reading", "seen", Family::Evidence),
        ],
        &[
            checkpoint(
                "resolved",
                &[
                    Event::Introduce("first"),
                    Event::Introduce("second"),
                    Event::Introduce("reading"),
                    link("first", "slot", RelationKind::DerivedFrom),
                    link("second", "slot", RelationKind::DerivedFrom),
                    link("reading", "first", RelationKind::Supports),
                ],
            ),
            checkpoint(
                "crossed",
                &[link("reading", "first", RelationKind::Contradicts)],
            ),
        ],
        &[query("slot", "slot")],
    );
    assert_eq!(refusal(&CROSSED_LATER), slot);
    Ok(())
}

/// `count` readings, each linked to one `target` by all four relations, and a
/// note the query asks for. With `later`, the last reading and its edges arrive
/// at a second checkpoint.
fn fanned(target: Artifact, count: usize, later: bool) -> Scenario {
    let mut artifacts = vec![NOTE, target];
    let mut first = vec![Event::Introduce("note")];
    if matches!(target.kind, Kind::Record(_)) {
        first.push(Event::Introduce(target.id));
    }
    let mut second = Vec::new();
    for (position, name) in names("reading", count).into_iter().enumerate() {
        artifacts.push(record(name, name, "seen", Family::Evidence));
        let events = if later && position + 1 == count {
            &mut second
        } else {
            &mut first
        };
        events.push(Event::Introduce(name));
        for relation in [
            RelationKind::DerivedFrom,
            RelationKind::Supports,
            RelationKind::Contradicts,
            RelationKind::Supersedes,
        ] {
            events.push(link(name, target.id, relation));
        }
    }
    let mut checkpoints = vec![checkpoint("first", first.leak())];
    if later {
        checkpoints.push(checkpoint("second", second.leak()));
    }
    scenario(artifacts.leak(), checkpoints.leak(), ASKED)
}

/// `scenario` with one more edge into `target` at its first checkpoint.
fn plus_one_edge(scenario: Scenario) -> Scenario {
    let mut checkpoints = scenario.checkpoints.to_vec();
    let mut events = checkpoints[0].events.to_vec();
    events.push(link("note", "target", RelationKind::Supports));
    checkpoints[0] = checkpoint(checkpoints[0].name, events.leak());
    Scenario {
        checkpoints: checkpoints.leak(),
        ..scenario
    }
}

#[test]
fn incoming_edges_stay_within_the_query_provenance_bound() -> Result<(), Error> {
    let stored = materialized("target", "target", "built");
    let settings = neural_stream_memory_ir_derived_state_eval::report::Settings::new(
        neural_stream_memory_ir_derived_state_eval::report::Maintenance::Rebuild,
        neural_stream_memory_ir_derived_state_eval::report::Gathering::Derivation,
    );
    let over = Some(Error::TooLarge {
        resource: "provenance edges",
    });
    // 256 edges into one stored artifact are the query core's own maximum and
    // 257 are refused, for a record as for a derived state.
    for target in [stored, record("target", "target", "noted", Family::Episode)] {
        neural_stream_memory_ir_derived_state_eval::evaluate(&fanned(target, 64, false), settings)?;
        assert_eq!(refusal(&plus_one_edge(fanned(target, 64, false))), over);
        assert_eq!(refusal(&fanned(target, 65, false)), over);
    }
    // That holds at every checkpoint, not only the first.
    assert_eq!(refusal(&fanned(stored, 65, true)), over);
    // A computed state is never stored, so no provenance is read for it.
    neural_stream_memory_ir_derived_state_eval::evaluate(
        &fanned(computed("target", "target", "derived"), 65, false),
        settings,
    )?;
    Ok(())
}
