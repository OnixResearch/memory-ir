//! The frozen comparison corpus (issue #5): small scenarios that exercise the
//! positive fragment's shapes, plus declared-outside cases for coverage.
//!
//! Chains, diamonds, a shared prerequisite, multiple values, a missing
//! mandatory premise, withdrawal, an unlinked edge, and two orderings of
//! independent events. Threshold, resolution, supersession, unknown-artifact
//! and derived-retraction fixtures are here only so the report can state that
//! they are unsupported rather than silently skipped.

use crate::support::{checkpoint, claim, link, materialized, query, record, Family};
use neural_stream_memory_ir_derived_state_eval::fixture::{
    Artifact, Checkpoint, Edge, Event, Query, Scenario,
};
use neural_stream_memory_ir_planner_core::{EdgeProvenance, RelationKind};

const fn scenario(
    name: &'static str,
    artifacts: &'static [Artifact],
    checkpoints: &'static [Checkpoint],
    queries: &'static [Query],
) -> Scenario {
    Scenario {
        name,
        artifacts,
        checkpoints,
        queries,
    }
}

const fn derived(source: &'static str, target: &'static str) -> Edge {
    Edge {
        source,
        target,
        relation: RelationKind::DerivedFrom,
        provenance: EdgeProvenance::Declared,
    }
}

const fn derived_link(source: &'static str, target: &'static str) -> Event {
    Event::Link(derived(source, target))
}

/// A chain: `a` derives from `b` derives from the record `c`.
pub const CHAIN: Scenario = scenario(
    "chain",
    &[
        record("c", "c.value", "3", family()),
        materialized("b", "b.value", "2"),
        materialized("a", "a.value", "1"),
    ],
    &[checkpoint(
        "linked",
        &[
            Event::Introduce("c"),
            derived_link("c", "b"),
            derived_link("b", "a"),
        ],
    )],
    &[query("a", "a.value")],
);

/// A diamond: `a` needs both `b` and `c`, and both need `d`.
pub const DIAMOND: Scenario = scenario(
    "diamond",
    &[
        record("d", "d.value", "4", family()),
        materialized("b", "b.value", "2"),
        materialized("c", "c.value", "3"),
        materialized("a", "a.value", "1"),
    ],
    &[checkpoint(
        "linked",
        &[
            Event::Introduce("d"),
            derived_link("d", "b"),
            derived_link("d", "c"),
            derived_link("b", "a"),
            derived_link("c", "a"),
        ],
    )],
    &[query("a", "a.value")],
);

/// Two derived states sharing one prerequisite record.
pub const SHARED: Scenario = scenario(
    "shared",
    &[
        record("d", "d.value", "4", family()),
        materialized("b", "b.value", "2"),
        materialized("c", "c.value", "3"),
    ],
    &[checkpoint(
        "linked",
        &[
            Event::Introduce("d"),
            derived_link("d", "b"),
            derived_link("d", "c"),
        ],
    )],
    &[query("b", "b.value"), query("c", "c.value")],
);

/// Two records stating different values for one key: a conflicting answer.
pub const MULTI_VALUE: Scenario = scenario(
    "multi-value",
    &[
        record("left", "amount", "10", family()),
        record("right", "amount", "20", family()),
    ],
    &[checkpoint(
        "both",
        &[Event::Introduce("left"), Event::Introduce("right")],
    )],
    &[query("amount", "amount")],
);

/// `sum` needs both records; retracting one must withdraw the conclusion.
pub const MISSING_PREMISE: Scenario = scenario(
    "missing-premise",
    &[
        record("left", "left.value", "10", family()),
        record("right", "right.value", "20", family()),
        materialized("sum", "sum.value", "30"),
    ],
    &[
        checkpoint(
            "both",
            &[
                Event::Introduce("left"),
                Event::Introduce("right"),
                derived_link("left", "sum"),
                derived_link("right", "sum"),
            ],
        ),
        checkpoint("retracted", &[Event::Retract("right")]),
    ],
    &[query("sum", "sum.value")],
);

/// One input is missing from the start: nothing derives, and that is explicit.
pub const PARTIAL: Scenario = scenario(
    "partial",
    &[
        record("left", "left.value", "10", family()),
        materialized("sum", "sum.value", "30"),
    ],
    &[checkpoint(
        "linked",
        &[Event::Introduce("left"), derived_link("left", "sum")],
    )],
    &[query("sum", "sum.value")],
);

/// Withdrawal and unlink both remove a conclusion on fresh recomputation.
pub const WITHDRAWAL: Scenario = scenario(
    "withdrawal",
    &[
        record("base", "base.value", "7", family()),
        materialized("top", "top.value", "8"),
    ],
    &[
        checkpoint(
            "linked",
            &[Event::Introduce("base"), derived_link("base", "top")],
        ),
        checkpoint("unlinked", &[Event::Unlink(derived("base", "top"))]),
        checkpoint("relinked", &[derived_link("base", "top")]),
        checkpoint("retracted", &[Event::Retract("base")]),
    ],
    &[query("top", "top.value")],
);

/// The same independent events in two orders: answers must not move.
pub const REORDER_A: Scenario = scenario(
    "reorder-a",
    &[
        record("x", "x.value", "1", family()),
        record("y", "y.value", "2", family()),
        materialized("top", "top.value", "3"),
    ],
    &[checkpoint(
        "linked",
        &[
            Event::Introduce("x"),
            Event::Introduce("y"),
            derived_link("x", "top"),
            derived_link("y", "top"),
        ],
    )],
    &[query("top", "top.value"), query("x", "x.value")],
);

/// [`REORDER_A`]'s events, reversed.
pub const REORDER_B: Scenario = scenario(
    "reorder-b",
    &[
        record("x", "x.value", "1", family()),
        record("y", "y.value", "2", family()),
        materialized("top", "top.value", "3"),
    ],
    &[checkpoint(
        "linked",
        &[
            Event::Introduce("y"),
            Event::Introduce("x"),
            derived_link("x", "top"),
            derived_link("y", "top"),
        ],
    )],
    &[query("top", "top.value"), query("x", "x.value")],
);

/// [`REORDER_A`]'s events with the links before the introductions, which no
/// evaluator may read as a different history.
#[allow(dead_code)]
const REORDER_LINKS_FIRST: Scenario = scenario(
    "reorder-links-first",
    &[
        record("x", "x.value", "1", family()),
        record("y", "y.value", "2", family()),
        materialized("top", "top.value", "3"),
    ],
    &[checkpoint(
        "linked",
        &[
            derived_link("y", "top"),
            derived_link("x", "top"),
            Event::Introduce("y"),
            Event::Introduce("x"),
        ],
    )],
    &[query("top", "top.value"), query("x", "x.value")],
);

/// Outside the fragment: an artifact needs one holding support.
pub const THRESHOLD: Scenario = scenario(
    "threshold",
    &[
        record("reading", "reading.value", "24c", family()),
        claim("warm", "room.condition", "warm", 1),
    ],
    &[checkpoint(
        "supported",
        &[
            Event::Introduce("reading"),
            Event::Introduce("warm"),
            link("reading", "warm", RelationKind::Supports),
        ],
    )],
    &[query("warm", "room.condition")],
);

/// Outside the fragment: a conflict resolution.
pub const RESOLUTION: Scenario = scenario(
    "resolution",
    &[
        claim("first", "slot.value", "am", 0),
        claim("second", "slot.value", "pm", 0),
        neural_stream_memory_ir_derived_state_eval::fixture::Artifact {
            id: "slot",
            key: "slot.value",
            kind: neural_stream_memory_ir_derived_state_eval::fixture::Kind::Resolution,
            family: family(),
            minimum_support: 0,
        },
    ],
    &[checkpoint(
        "claims",
        &[
            Event::Introduce("first"),
            Event::Introduce("second"),
            derived_link("first", "slot"),
            derived_link("second", "slot"),
        ],
    )],
    &[query("slot", "slot.value")],
);

/// Outside the fragment: an edge supersedes its target.
pub const SUPERSESSION: Scenario = scenario(
    "supersession",
    &[
        record("old", "amount", "10", family()),
        record("new", "amount", "20", family()),
    ],
    &[checkpoint(
        "superseded",
        &[
            Event::Introduce("old"),
            Event::Introduce("new"),
            link("new", "old", RelationKind::Supersedes),
        ],
    )],
    &[query("amount", "amount")],
);

/// Outside the fragment: an edge names an artifact the fixture does not declare.
pub const UNKNOWN_ARTIFACT: Scenario = scenario(
    "unknown-artifact",
    &[materialized("top", "top.value", "1")],
    &[checkpoint("linked", &[derived_link("absent", "top")])],
    &[query("top", "top.value")],
);

/// Outside the fragment: a derived state is retracted.
pub const DERIVED_RETRACTION: Scenario = scenario(
    "derived-retraction",
    &[
        record("base", "base.value", "7", family()),
        materialized("top", "top.value", "8"),
    ],
    &[
        checkpoint(
            "linked",
            &[Event::Introduce("base"), derived_link("base", "top")],
        ),
        checkpoint("retracted", &[Event::Retract("top")]),
    ],
    &[query("top", "top.value")],
);

/// A scenario whose unlink names an edge the history never recorded: the input
/// is incomplete, which must be reported rather than answered.
pub const INCOMPLETE_UNLINK: Scenario = scenario(
    "incomplete-unlink",
    &[
        record("base", "base.value", "7", family()),
        materialized("top", "top.value", "1"),
    ],
    &[checkpoint(
        "unlinked",
        &[Event::Unlink(derived("base", "top"))],
    )],
    &[query("top", "top.value")],
);

/// Every corpus fixture whose semantics are inside the fragment.
pub const SUPPORTED: [&Scenario; 8] = [
    &CHAIN,
    &DIAMOND,
    &SHARED,
    &MULTI_VALUE,
    &MISSING_PREMISE,
    &PARTIAL,
    &WITHDRAWAL,
    &REORDER_A,
];

/// Every corpus fixture declared outside the fragment, with its expected label.
pub const UNSUPPORTED: [(&Scenario, &str); 5] = [
    (&THRESHOLD, "support-threshold"),
    (&RESOLUTION, "resolution"),
    (&SUPERSESSION, "supersession"),
    (&UNKNOWN_ARTIFACT, "unknown-artifact"),
    (&DERIVED_RETRACTION, "derived-retraction"),
];

/// A fixture the pack declares, kept here so its exclusion is asserted too.
pub fn pack_fixtures() -> Vec<&'static Scenario> {
    neural_stream_memory_ir_derived_state_eval::pack::PACK.to_vec()
}

/// The family the corpus records use; the cross-check does not filter on it.
const fn family() -> Family {
    Family::Episode
}
