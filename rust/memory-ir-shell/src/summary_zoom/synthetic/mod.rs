//! Private public-synthetic benchmark host and separated final evaluation.
//! No production authority or general persistence is claimed.

pub(crate) const SOURCE_GATE: &str =
    "<home>/scratch/ns-summary-zoom-d-source-20261008/gate-D-v2-final";

mod arm;
#[path = "policy/audit.rs"]
mod audit;
#[path = "policy/authority.rs"]
mod authority;
#[path = "policy/cases.rs"]
mod cases;
#[path = "io/clock.rs"]
pub(crate) mod clock;
mod extract;
mod finalevaluator;
mod finalgate;
#[path = "io/git.rs"]
mod git;
/// Explicit synthetic-only observed repository and policy ports.
pub mod host;
#[path = "policy/identity.rs"]
mod identity;
#[path = "io/meter.rs"]
mod meter;
/// Owned pinned local backend; never a shared Ollama listener.
pub mod model;
#[path = "io/prompt.rs"]
mod prompt;
#[path = "io/query.rs"]
mod query;
mod run;
#[path = "policy/score.rs"]
mod score;
pub use identity::{BuildSource, encode_source_descriptor};
#[path = "io/tree.rs"]
mod tree;

pub use cases::Partition;
pub use cases::{check_source_disjointness, source_certificate};
pub use clock::wall_unix_ns;
pub use extract::{effect, omitted_payload};
pub use finalevaluator::{FinalPaths, seal_final};
pub use finalgate::{
    ApprovedOperation, EvaluatorAction, ParentRelease, Reviewer, Revision, launch,
    prepare_final_witness,
};
pub use run::{Options, Report, execute_partition};
