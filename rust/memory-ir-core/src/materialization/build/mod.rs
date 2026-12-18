//! Read-only admission of build observations, not execution or tensor semantics.

mod access;
mod content;
pub(crate) mod host;
mod linkage;
mod model;
mod observation;

pub use access::{
    authorize_read, check_read_sizes, check_read_time, finish_read, ReadPermit, ReadTimeError,
};
pub use content::{accept_contents, Contents, MeasuredProduct};
pub use host::{check_context, Authority, Context, Witness};
pub use linkage::{inspect_record, IdentityKind, RecordBinding, RecordEvidence};
pub use model::{Cache, Error, Observation, Outcome, Product, Role, Scope};
pub use observation::{inspect, Evidence, Inspection};
