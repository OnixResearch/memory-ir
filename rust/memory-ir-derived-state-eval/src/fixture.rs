//! Symbolic fixture model: records, derived states, edges, and checkpoints.
//!
//! Every artifact is one ground atom, `key = value`. A history starts empty;
//! each checkpoint applies its events in order. Records enter and leave only
//! through events. Derived states are rules over the dependency edges, which
//! use the planner's own relation vocabulary:
//!
//! - `DerivedFrom`: a derived state holds only while every input holds, and a
//!   resolution chooses among its `DerivedFrom` claims.
//! - `Supports`: an artifact holds only while at least `minimum_support`
//!   distinct sources holding a `Supports` edge into it hold.
//! - `Contradicts` and `Supersedes`: an artifact does not hold while any source
//!   of such an edge into it holds.
//!
//! Negation is stratified because every checkpoint's edges must be acyclic.

/// One symbolic artifact: the ground atom `key = value` and how it holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Artifact {
    /// Stable artifact identity.
    pub id: &'static str,
    /// Predicate the artifact states or derives. A query asks for one key.
    pub key: &'static str,
    /// How the artifact holds and which value it carries.
    pub kind: Kind,
    /// Payload family the repository stores it under; retrieval filters on it.
    pub family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    /// Distinct holding `Supports` sources the artifact needs to hold.
    pub minimum_support: u16,
}

/// How an artifact holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A record a history introduces and may retract; it states its value.
    Record(&'static str),
    /// A derived state the repository stores and must keep current.
    Materialized(&'static str),
    /// A derived state computed from gathered inputs only when a question
    /// needs it; it is never stored.
    Computed(&'static str),
    /// A conflict resolution: the value of the `DerivedFrom` claim with the
    /// strictly greatest number of holding supports. A tie selects nothing.
    Resolution,
}

impl Kind {
    /// Return the value a record or derived state carries; a resolution
    /// carries its selected claim's value instead.
    #[must_use]
    pub const fn stated_value(self) -> Option<&'static str> {
        match self {
            Self::Record(value) | Self::Materialized(value) | Self::Computed(value) => Some(value),
            Self::Resolution => None,
        }
    }
}

/// Directed dependency edge from a source to the artifact that depends on it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Edge {
    /// Dependency source.
    pub source: &'static str,
    /// Dependent artifact.
    pub target: &'static str,
    /// Dependency meaning.
    pub relation: neural_stream_memory_ir_planner_core::RelationKind,
    /// Whether the edge was declared by an artifact or inferred by a shell rule.
    pub provenance: neural_stream_memory_ir_planner_core::EdgeProvenance,
}

/// One history event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    /// A record enters the history.
    Introduce(&'static str),
    /// A record is withdrawn. Retraction is terminal.
    Retract(&'static str),
    /// A dependency edge is recorded.
    Link(Edge),
    /// A recorded dependency edge is withdrawn.
    Unlink(Edge),
}

/// One checkpoint: events applied together, after which queries are asked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Checkpoint {
    /// Checkpoint name.
    pub name: &'static str,
    /// Events in application order.
    pub events: &'static [Event],
}

/// A tracked query, asked at every checkpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Query {
    /// Query name.
    pub name: &'static str,
    /// Key whose current value the query asks for.
    pub key: &'static str,
    /// Families the question itself asks for, before any derivation-following
    /// gathering.
    pub families: &'static [neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily],
}

/// One symbolic scenario: artifacts, an evolving history, and tracked queries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scenario {
    /// Scenario name.
    pub name: &'static str,
    /// Every artifact the history or its rules can name.
    pub artifacts: &'static [Artifact],
    /// Checkpoints in history order.
    pub checkpoints: &'static [Checkpoint],
    /// Queries tracked across every checkpoint.
    pub queries: &'static [Query],
}
