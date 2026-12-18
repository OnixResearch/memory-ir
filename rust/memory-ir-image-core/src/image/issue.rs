/// Deterministic linker rejection for malformed complete inputs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Required current time is absent.
    MissingCurrentTime,
    /// Required identity is the all-zero sentinel.
    MissingIdentity,
    /// Request and policy identities differ.
    PolicyIdentityMismatch,
    /// Policy or budget bounds are zero, inconsistent, or exceeded.
    InvalidBounds,
    /// Principal authority is expired, mismatched, duplicated, or denied.
    AuthorityDenied,
    /// Candidate or Progress facts are duplicated or exceed input bounds.
    InvalidInput,
    /// Candidate has no immutable provenance.
    MissingProvenance,
    /// Context-token arithmetic exceeded the fixed width.
    BudgetOverflow,
}
