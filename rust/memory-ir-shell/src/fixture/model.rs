/// Shared fixture schema consumed by Python and Rust.
pub const SCHEMA: &str = "neural-stream.memory-ir-invalidation-fixtures.v2";

/// One transport edge from the shared JSON fixture.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// Dependency source identity.
    pub source: String,
    /// Dependent target identity.
    pub target: String,
    /// One of the four accepted relation names.
    pub relation: String,
    /// Declared or inferred edge provenance.
    pub provenance: String,
}

/// One normalized invalidation trigger.
#[derive(Clone, Debug, serde::Deserialize, Eq, Ord, PartialEq, PartialOrd, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    /// Immediate source identity.
    pub from: String,
    /// Relation name.
    pub relation: String,
    /// Edge provenance.
    pub provenance: String,
}

/// One normalized closure row shared across implementations.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Closure {
    /// Affected artifact identity.
    pub artifact_id: String,
    /// Nearest distance from the retracted root.
    pub distance: u32,
    /// Strongest required invalidation outcome.
    pub outcome: String,
    /// Sorted distinct immediate triggers.
    pub triggers: Vec<Trigger>,
}

/// One positive exact-closure fixture case.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// Stable case identity.
    pub id: String,
    /// Complete graph node identities.
    pub nodes: Vec<String>,
    /// Complete graph edges.
    pub edges: Vec<Edge>,
    /// Retraction root.
    pub retracted: String,
    /// Frozen exact closure oracle.
    pub expected_closure: Vec<Closure>,
}

/// Shared suite envelope.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Suite {
    /// Exact fixture schema.
    pub schema: String,
    /// Positive parity cases.
    pub cases: Vec<Case>,
}

/// Rust observation for one case.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Observation {
    /// Stable case identity.
    pub id: String,
    /// Frozen oracle copied from the fixture.
    pub expected_closure: Vec<Closure>,
    /// Closure observed from the production core.
    pub observed_closure: Vec<Closure>,
    /// Whether the complete normalized closure matches.
    pub exact_match: bool,
}

/// Direct positive and expected-negative controls.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ControlObservation {
    /// Backward valid time fails in the functional core.
    pub bitemporal_rejected: bool,
    /// Unknown root fails in the functional core.
    pub unknown_identity_rejected: bool,
    /// Duplicate graph fact fails in the functional core.
    pub duplicate_edge_rejected: bool,
    /// Cyclic closure terminates without returning the root.
    pub cycle_safe: bool,
    /// The genuine packed bytes pass Kamacite verification and changed ones
    /// fail it: a trailing byte, an overflowing length prefix, an extra
    /// `<Some>` field, a set where a sequence belongs, and a changed value.
    pub canonical_corruption_rejected: bool,
    /// The receipt and envelope record the source and canonical identities
    /// computed from the control's bytes, each under its own nominal domain.
    pub nominal_domains_distinct: bool,
    /// Adapter receipt records no protected effect or publication authority.
    pub authority_not_granted: bool,
}

impl ControlObservation {
    /// Return true only when every frozen control passed.
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.bitemporal_rejected
            && self.unknown_identity_rejected
            && self.duplicate_edge_rejected
            && self.cycle_safe
            && self.canonical_corruption_rejected
            && self.nominal_domains_distinct
            && self.authority_not_granted
    }
}

/// Fixture translation, core, or adapter failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Shared fixture uses an unsupported schema.
    UnsupportedSchema(String),
    /// Stable case identity is empty or duplicated.
    InvalidCaseIdentity(String),
    /// Edge relation is unknown.
    UnknownRelation(String),
    /// Edge provenance is unknown.
    UnknownProvenance(String),
    /// Typed core rejected fixture input.
    Domain(neural_stream_memory_ir_contracts_core::DomainError),
    /// The invalidation planner rejected graph input.
    Graph(neural_stream_memory_ir_planner_core::GraphError),
    /// Kamacite adapter rejected a control input.
    Adapter(crate::kamacite::error::Failure),
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedSchema(value) => {
                write!(formatter, "unsupported fixture schema {value}")
            }
            Self::InvalidCaseIdentity(value) => {
                write!(formatter, "invalid fixture case identity {value:?}")
            }
            Self::UnknownRelation(value) => write!(formatter, "unknown fixture relation {value}"),
            Self::UnknownProvenance(value) => {
                write!(formatter, "unknown fixture provenance {value}")
            }
            Self::Domain(error) => write!(formatter, "fixture core rejection: {error:?}"),
            Self::Graph(error) => write!(formatter, "fixture core rejection: {error:?}"),
            Self::Adapter(error) => write!(formatter, "fixture adapter rejection: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<neural_stream_memory_ir_contracts_core::DomainError> for Error {
    fn from(value: neural_stream_memory_ir_contracts_core::DomainError) -> Self {
        Self::Domain(value)
    }
}

impl From<neural_stream_memory_ir_planner_core::GraphError> for Error {
    fn from(value: neural_stream_memory_ir_planner_core::GraphError) -> Self {
        Self::Graph(value)
    }
}

impl From<crate::kamacite::error::Failure> for Error {
    fn from(value: crate::kamacite::error::Failure) -> Self {
        Self::Adapter(value)
    }
}
