//! The published fixture pack: four synthetic scenarios with fictional values.
//!
//! | Scenario | What changes | Planner outcome it exercises |
//! |---|---|---|
//! | [`DERIVED_FROM_DISABLE`] | a payment behind a two-level derivation is retracted, then a record restates the shipment | `Disable` |
//! | [`SUPPORTS_TAINT`] | a claim's two supports are retracted one at a time | `Taint` |
//! | [`SUPPORT_EDGE_IMPLICIT`] | inferred support edges, and no record, move a resolved meeting slot; the earlier proposal's e-mail is then retracted | none for the move when rooted at retractions (`decide_conflict` refreshes it); `Taint` and `Disable` once the e-mail is retracted |
//! | [`SUPERSESSION_GATHER`] | a record is superseded and the supersession is then retracted; a question-time derivation needs inputs from two families | `Reevaluate` |

type Family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
type Relation = neural_stream_memory_ir_planner_core::RelationKind;
type Artifact = crate::fixture::Artifact;
type Checkpoint = crate::fixture::Checkpoint;
type Edge = crate::fixture::Edge;
type Event = crate::fixture::Event;
type Kind = crate::fixture::Kind;
type Query = crate::fixture::Query;

/// Every scenario in the pack.
pub const PACK: [&crate::fixture::Scenario; 4] = [
    &DERIVED_FROM_DISABLE,
    &SUPPORTS_TAINT,
    &SUPPORT_EDGE_IMPLICIT,
    &SUPERSESSION_GATHER,
];

/// A settlement derived from an invoice and a payment, and a shipment derived
/// from the settlement. The payment is charged back, so both derived states
/// lose their derivation although no record names them; then an operator
/// record states the shipment directly.
pub const DERIVED_FROM_DISABLE: crate::fixture::Scenario = crate::fixture::Scenario {
    name: "derived-from-disable",
    artifacts: &[
        record("invoice", "invoice.amount", "120", Family::Evidence),
        record("payment", "payment.amount", "120", Family::Evidence),
        materialized("settled", "order.settled", "yes", Family::VerifiedClaim),
        materialized("shipment", "order.shipment", "released", Family::Episode),
        record("hold", "order.shipment", "held", Family::Episode),
    ],
    checkpoints: &[
        Checkpoint {
            name: "opened",
            events: &[
                Event::Introduce("invoice"),
                Event::Introduce("payment"),
                Event::Link(declared("invoice", "settled", Relation::DerivedFrom)),
                Event::Link(declared("payment", "settled", Relation::DerivedFrom)),
                Event::Link(declared("settled", "shipment", Relation::DerivedFrom)),
            ],
        },
        Checkpoint {
            name: "chargeback",
            events: &[Event::Retract("payment")],
        },
        Checkpoint {
            name: "hold",
            events: &[Event::Introduce("hold")],
        },
    ],
    queries: &[
        Query {
            name: "shipment",
            key: "order.shipment",
            families: &[Family::Episode],
        },
        Query {
            name: "settlement",
            key: "order.settled",
            families: &[Family::VerifiedClaim],
        },
        Query {
            name: "invoice",
            key: "invoice.amount",
            families: &[Family::Evidence],
        },
    ],
};

/// A room-condition claim needs one holding reading of two, and a fan mode is
/// derived from it. Retracting one reading leaves the claim supported; the
/// planner still taints it. Retracting the other removes it.
pub const SUPPORTS_TAINT: crate::fixture::Scenario = crate::fixture::Scenario {
    name: "supports-taint",
    artifacts: &[
        record("sensor-a", "sensor.a.reading", "24c", Family::Evidence),
        record("sensor-b", "sensor.b.reading", "25c", Family::Evidence),
        claim("warm", "room.condition", "warm", 1),
        materialized("fan", "fan.mode", "on", Family::Episode),
    ],
    checkpoints: &[
        Checkpoint {
            name: "readings",
            events: &[
                Event::Introduce("sensor-a"),
                Event::Introduce("sensor-b"),
                Event::Introduce("warm"),
                Event::Link(declared("sensor-a", "warm", Relation::Supports)),
                Event::Link(declared("sensor-b", "warm", Relation::Supports)),
                Event::Link(declared("warm", "fan", Relation::DerivedFrom)),
            ],
        },
        Checkpoint {
            name: "recalibrated",
            events: &[Event::Retract("sensor-a")],
        },
        Checkpoint {
            name: "offline",
            events: &[Event::Retract("sensor-b")],
        },
    ],
    queries: &[
        Query {
            name: "fan",
            key: "fan.mode",
            families: &[Family::Episode],
        },
        Query {
            name: "room",
            key: "room.condition",
            families: &[Family::CandidateClaim],
        },
    ],
};

/// Two proposals for a meeting slot, resolved by the conflict policy. A shell
/// rule then infers that the invite and the room booking support the later
/// proposal: two support edges, and no record, move the resolved slot. Finally
/// the e-mail behind the earlier proposal is retracted.
pub const SUPPORT_EDGE_IMPLICIT: crate::fixture::Scenario = crate::fixture::Scenario {
    name: "support-edge-implicit",
    artifacts: &[
        record("email", "email.time", "10:00", Family::Evidence),
        record("invite", "invite.time", "11:00", Family::Evidence),
        record("booking", "booking.time", "11:00", Family::Evidence),
        claim("proposal-10", "meeting.proposal", "10:00", 1),
        claim("proposal-11", "meeting.proposal", "11:00", 1),
        Artifact {
            id: "slot",
            key: "meeting.slot",
            kind: Kind::Resolution,
            family: Family::VerifiedClaim,
            minimum_support: 0,
        },
    ],
    checkpoints: &[
        Checkpoint {
            name: "proposed",
            events: &[
                Event::Introduce("email"),
                Event::Introduce("invite"),
                Event::Introduce("booking"),
                Event::Introduce("proposal-10"),
                Event::Introduce("proposal-11"),
                Event::Link(declared("email", "proposal-10", Relation::Supports)),
                Event::Link(declared("proposal-10", "slot", Relation::DerivedFrom)),
                Event::Link(declared("proposal-11", "slot", Relation::DerivedFrom)),
            ],
        },
        Checkpoint {
            name: "linked",
            events: &[
                Event::Link(inferred("invite", "proposal-11", Relation::Supports)),
                Event::Link(inferred("booking", "proposal-11", Relation::Supports)),
            ],
        },
        Checkpoint {
            name: "withdrawn",
            events: &[Event::Retract("email")],
        },
    ],
    queries: &[Query {
        name: "slot",
        key: "meeting.slot",
        families: &[Family::VerifiedClaim],
    }],
};

/// A commute city derived at question time from an employer episode and the
/// company's office record. The office is superseded by a move, and the move
/// is then retracted, which restores the original office.
pub const SUPERSESSION_GATHER: crate::fixture::Scenario = crate::fixture::Scenario {
    name: "supersession-gather",
    artifacts: &[
        record("employer", "employment.company", "acme", Family::Episode),
        record("office", "company.city", "paris", Family::Evidence),
        record("office-move", "company.city", "berlin", Family::Evidence),
        computed("commute-paris", "commute.city", "paris"),
        computed("commute-berlin", "commute.city", "berlin"),
    ],
    checkpoints: &[
        Checkpoint {
            name: "hired",
            events: &[
                Event::Introduce("employer"),
                Event::Introduce("office"),
                Event::Link(declared("employer", "commute-paris", Relation::DerivedFrom)),
                Event::Link(declared("office", "commute-paris", Relation::DerivedFrom)),
            ],
        },
        Checkpoint {
            name: "moved",
            events: &[
                Event::Introduce("office-move"),
                Event::Link(declared("office-move", "office", Relation::Supersedes)),
                Event::Link(declared(
                    "employer",
                    "commute-berlin",
                    Relation::DerivedFrom,
                )),
                Event::Link(declared(
                    "office-move",
                    "commute-berlin",
                    Relation::DerivedFrom,
                )),
            ],
        },
        Checkpoint {
            name: "move-cancelled",
            events: &[Event::Retract("office-move")],
        },
    ],
    queries: &[
        Query {
            name: "commute",
            key: "commute.city",
            families: &[Family::Episode],
        },
        Query {
            name: "office",
            key: "company.city",
            families: &[Family::Evidence],
        },
    ],
};

const fn record(
    id: &'static str,
    key: &'static str,
    value: &'static str,
    family: Family,
) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Record(value),
        family,
        minimum_support: 0,
    }
}

const fn claim(
    id: &'static str,
    key: &'static str,
    value: &'static str,
    minimum_support: u16,
) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Record(value),
        family: Family::CandidateClaim,
        minimum_support,
    }
}

const fn materialized(
    id: &'static str,
    key: &'static str,
    value: &'static str,
    family: Family,
) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Materialized(value),
        family,
        minimum_support: 0,
    }
}

const fn computed(id: &'static str, key: &'static str, value: &'static str) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Computed(value),
        family: Family::Episode,
        minimum_support: 0,
    }
}

const fn declared(source: &'static str, target: &'static str, relation: Relation) -> Edge {
    Edge {
        source,
        target,
        relation,
        provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
    }
}

const fn inferred(source: &'static str, target: &'static str, relation: Relation) -> Edge {
    Edge {
        source,
        target,
        relation,
        provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Inferred,
    }
}
