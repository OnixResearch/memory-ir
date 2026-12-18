//! The frozen positive fragment this cross-check evaluates (issue #5).
//!
//! # Fragment
//!
//! Positive, finite-domain and function-free, over the fixture model's own
//! vocabulary. An artifact holds in a view when one of these rules derives it:
//!
//! ```text
//! holds(X, V) :- record(X, V), present(X), not retracted(X)
//! holds(X, V) :- derived(X, V), inputs(X, [P1 .. Pn]), n > 0, holds(P1)..holds(Pn)
//! answer(Q, V) :- query(Q, K), artifact_key(X, K), holds(X, V)
//! ```
//!
//! Every premise of a derived artifact holds: a materialized or computed
//! artifact whose one input is absent does not hold, and neither does one whose
//! other input is absent. Empty premise sets never derive.
//!
//! # Excluded, and reported instead of dropped
//!
//! Support thresholds (`minimum_support > 0`), conflict resolutions, and the
//! `Contradicts` and `Supersedes` relations are outside the fragment, along
//! with an edge naming an artifact the fixture does not declare and a
//! retraction of a derived state. A fixture that uses one is reported as
//! unsupported with that reason; its answers are never compared, and the
//! evaluator never returns an empty success for it.
//!
//! Answer values, the `Unknown`/`Value`/`Conflicting` shape, artifact
//! occurrences (two records stating one key and value are two artifacts), and
//! withdrawal behaviour inside the fragment are preserved exactly.
//!
//! # Not claimed
//!
//! No defeater, threshold, resolution or tie semantics; no minimal support
//! witnesses (gold's separate operation); no completeness claim for fixtures
//! outside the fragment.

use neural_stream_memory_ir_derived_state_eval::fixture::{Kind, Scenario};
use neural_stream_memory_ir_planner_core::RelationKind;

/// Fixture fact schema the cross-check binds to.
pub const FACT_SCHEMA: &str = "memory-ir.derived-state-fixture.v1";

/// Rule revision of the fragment above.
pub const RULE_REVISION: &str = "positive-fragment.v1";

/// Evaluator semantics the independent implementation uses.
pub const SEMANTICS_REVISION: &str = "ground-instance-fixpoint.all-premise.v1";

/// Why a fixture lies outside the fragment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Exclusion {
    /// An artifact needs a positive number of holding supports.
    SupportThreshold,
    /// An artifact is a conflict resolution.
    Resolution,
    /// An edge contradicts its target.
    Contradiction,
    /// An edge supersedes its target.
    Supersession,
    /// A record is retracted that the fixture also derives.
    DerivedRetraction,
    /// An edge names an artifact the fixture does not declare.
    UnknownArtifact,
}

impl Exclusion {
    /// The reason as a stable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SupportThreshold => "support-threshold",
            Self::Resolution => "resolution",
            Self::Contradiction => "contradiction",
            Self::Supersession => "supersession",
            Self::DerivedRetraction => "derived-retraction",
            Self::UnknownArtifact => "unknown-artifact",
        }
    }
}

/// Classify a fixture: `Ok` when every artifact, edge and event is inside the
/// fragment, otherwise the first exclusion in artifact, edge, event order.
pub fn classify(scenario: &Scenario) -> Result<(), Exclusion> {
    for artifact in scenario.artifacts {
        if artifact.minimum_support > 0 {
            return Err(Exclusion::SupportThreshold);
        }
        if artifact.kind == Kind::Resolution {
            return Err(Exclusion::Resolution);
        }
    }
    for checkpoint in scenario.checkpoints {
        for event in checkpoint.events {
            let edge = match event {
                neural_stream_memory_ir_derived_state_eval::fixture::Event::Link(edge)
                | neural_stream_memory_ir_derived_state_eval::fixture::Event::Unlink(edge) => {
                    Some(*edge)
                }
                neural_stream_memory_ir_derived_state_eval::fixture::Event::Introduce(_)
                | neural_stream_memory_ir_derived_state_eval::fixture::Event::Retract(_) => None,
            };
            if let Some(edge) = edge {
                match edge.relation {
                    RelationKind::Contradicts => return Err(Exclusion::Contradiction),
                    RelationKind::Supersedes => return Err(Exclusion::Supersession),
                    RelationKind::DerivedFrom | RelationKind::Supports => {}
                }
                for id in [edge.source, edge.target] {
                    if !scenario.artifacts.iter().any(|item| item.id == id) {
                        return Err(Exclusion::UnknownArtifact);
                    }
                }
            }
            if let neural_stream_memory_ir_derived_state_eval::fixture::Event::Retract(id) = event {
                let is_derived = scenario.artifacts.iter().any(|artifact| {
                    artifact.id == *id && !matches!(artifact.kind, Kind::Record(_))
                });
                if is_derived {
                    return Err(Exclusion::DerivedRetraction);
                }
            }
        }
    }
    Ok(())
}

/// The fragment's canonical definition: the rules, the exclusions and the two
/// revisions, one clause per line. Editing any of them changes
/// [`FROZEN_DIGEST`].
#[must_use]
pub fn definition() -> String {
    let mut text = String::new();
    for line in [
        "fragment positive-datalog.v1",
        "rule holds(X,V) :- record(X,V), present(X), not retracted(X)",
        "rule holds(X,V) :- derived(X,V), inputs(X,[P..]), n>0, holds(P) for every P",
        "rule answer(Q,V) :- query(Q,K), artifact_key(X,K), holds(X,V)",
        "exclude support-threshold",
        "exclude resolution",
        "exclude contradiction",
        "exclude supersession",
        "exclude derived-retraction",
        "exclude unknown-artifact",
        "fact-schema memory-ir.derived-state-fixture.v1",
        "rule-revision positive-fragment.v1",
        "semantics ground-instance-fixpoint.all-premise.v1",
    ] {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// FNV-1a 64-bit digest of [`definition`]. A change detector for the frozen
/// fragment, not a security digest; a deliberate edit updates the constant.
#[must_use]
pub fn digest(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Digest of the fragment as frozen in this file. Editing the fragment above
/// without updating this constant fails `the_fragment_is_frozen`.
pub const FROZEN_DIGEST: u64 = 16_812_492_302_219_757_987;
