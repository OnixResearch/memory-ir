#![allow(dead_code)]

use neural_stream_memory_ir_derived_state_eval::fixture::{
    Artifact, Checkpoint, Edge, Event, Kind, Query, Scenario,
};
use neural_stream_memory_ir_derived_state_eval::gold::{Answer, GoldQuery};
use neural_stream_memory_ir_derived_state_eval::report::{
    Evaluation, Gathering, Maintenance, QueryReport, Ratio, Settings,
};
use neural_stream_memory_ir_derived_state_eval::Error;

pub use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily as Family;
pub use neural_stream_memory_ir_planner_core::{EdgeProvenance, RelationKind};

pub type TestResult = Result<(), Error>;

pub fn evaluate(
    scenario: &Scenario,
    maintenance: Maintenance,
    gathering: Gathering,
) -> Result<Evaluation, Error> {
    neural_stream_memory_ir_derived_state_eval::evaluate(
        scenario,
        Settings::new(maintenance, gathering),
    )
}

/// The report for one query at one checkpoint, by name.
pub fn report<'a>(evaluation: &'a Evaluation, checkpoint: &str, query: &str) -> &'a QueryReport {
    let checkpoint = evaluation
        .checkpoints
        .iter()
        .find(|item| item.checkpoint == checkpoint)
        .unwrap_or_else(|| panic!("checkpoint {checkpoint} is in the evaluation"));
    checkpoint
        .queries
        .iter()
        .find(|item| item.query == query)
        .unwrap_or_else(|| panic!("query {query} is in the checkpoint"))
}

/// Gold for one query at one checkpoint, by name.
pub fn gold(scenario: &Scenario, checkpoint: &str, query: &str) -> Result<GoldQuery, Error> {
    let gold = neural_stream_memory_ir_derived_state_eval::gold::recompute(scenario)?;
    let checkpoint = gold
        .into_iter()
        .find(|item| item.checkpoint == checkpoint)
        .unwrap_or_else(|| panic!("checkpoint {checkpoint} is in the gold"));
    Ok(checkpoint
        .queries
        .into_iter()
        .find(|item| item.query == query)
        .unwrap_or_else(|| panic!("query {query} is in the checkpoint")))
}

/// The answer to one query at every checkpoint, in history order.
pub fn answers(evaluation: &Evaluation, query: &str) -> Vec<Answer> {
    evaluation
        .checkpoints
        .iter()
        .map(|checkpoint| {
            checkpoint
                .queries
                .iter()
                .find(|item| item.query == query)
                .map(|item| item.answer.clone())
                .unwrap_or_else(|| panic!("query {query} is in every checkpoint"))
        })
        .collect()
}

pub const fn ratio(hits: u32, total: u32) -> Ratio {
    Ratio::new(hits, total)
}

pub const fn record(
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

pub const fn claim(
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

pub const fn materialized(id: &'static str, key: &'static str, value: &'static str) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Materialized(value),
        family: Family::Episode,
        minimum_support: 0,
    }
}

pub const fn computed(id: &'static str, key: &'static str, value: &'static str) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Computed(value),
        family: Family::Episode,
        minimum_support: 0,
    }
}

pub const fn resolution(id: &'static str, key: &'static str) -> Artifact {
    Artifact {
        id,
        key,
        kind: Kind::Resolution,
        family: Family::VerifiedClaim,
        minimum_support: 0,
    }
}

pub const fn edge(source: &'static str, target: &'static str, relation: RelationKind) -> Edge {
    Edge {
        source,
        target,
        relation,
        provenance: EdgeProvenance::Declared,
    }
}

pub const fn link(source: &'static str, target: &'static str, relation: RelationKind) -> Event {
    Event::Link(edge(source, target, relation))
}

pub const fn checkpoint(name: &'static str, events: &'static [Event]) -> Checkpoint {
    Checkpoint { name, events }
}

pub const fn query(name: &'static str, key: &'static str) -> Query {
    Query {
        name,
        key,
        families: &[Family::Episode],
    }
}

pub const fn scenario(
    artifacts: &'static [Artifact],
    checkpoints: &'static [Checkpoint],
    queries: &'static [Query],
) -> Scenario {
    Scenario {
        name: "case",
        artifacts,
        checkpoints,
        queries,
    }
}
