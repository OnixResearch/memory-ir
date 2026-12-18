//! Canonical, authorization-bound derived candidate admission and readback.

pub(super) mod codec;
pub(crate) mod flow;
pub(crate) mod inspection;
mod model;
mod receipt;
pub(super) mod source;

pub use codec::ByteRange;
pub use codec::{canonical_manifest, leaf_identity};
pub use flow::{SourceSelection, admit};
pub use inspection::inspect;
pub use model::{ContentObservation, ContentPort, Error, SourceObservation, SourcePort};
pub use source::{ManifestInput, all_edges_from_manifest, edges_from_manifest};

#[cfg(test)]
pub(crate) mod test_support;
