//! Deterministic rejection of structurally invalid retention requests.

/// Structurally invalid retention input.
///
/// These rejections are about malformed or unbounded input, not about policy.
/// Policy refusals are returned as a decision, never as an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A bounded input collection exceeded the reviewed policy.
    LimitExceeded(&'static str),
    /// The same identity appeared twice in one bounded collection.
    DuplicateEntry(&'static str),
    /// Source or derivative copy inventory is inconsistent with its locations.
    InvalidInventory,
    /// A reviewed policy bound was zero or otherwise unusable.
    InvalidPolicy,
    /// An authority observation window ran backward.
    InvalidAuthorityWindow,
    /// A hold, hold release, derivative, rebuild, dependent approval, secret
    /// detector, or lineage identity is the all-zero absent identity.
    MissingIdentity,
}
