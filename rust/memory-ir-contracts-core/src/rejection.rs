/// Deterministic domain rejection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DomainError {
    /// Required text was empty.
    EmptyField(&'static str),
    /// The artifact content identity is the all-zero sentinel, so no bytes are
    /// bound to the envelope.
    MissingContentIdentity,
    /// Fixed-point score exceeded the allowed range.
    ScoreOutOfRange {
        /// Rejected score.
        value: u32,
    },
    /// World-valid interval ran backward.
    InvalidValidTime {
        /// Interval start.
        from: i64,
        /// Interval end.
        until: i64,
    },
    /// Artifact referenced itself in one relation.
    SelfReference {
        /// Relation field.
        relation: &'static str,
        /// Artifact identity.
        artifact_id: crate::types::ArtifactId,
    },
    /// Relation field contained the same identity twice.
    DuplicateRelation {
        /// Relation field.
        relation: &'static str,
        /// Duplicate artifact identity.
        artifact_id: crate::types::ArtifactId,
    },
    /// Artifact schema generation is unsupported.
    UnsupportedSchema {
        /// Required schema generation.
        expected: u16,
        /// Supplied schema generation.
        observed: u16,
    },
}
