/// Deterministic query or conformance rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A required identity is the all-zero sentinel.
    MissingIdentity,
    /// Caller and reviewed policy identities differ.
    PolicyIdentityMismatch,
    /// Query policy has zero or inconsistent limits.
    InvalidPolicy,
    /// A required filter set is empty, duplicated, or over its bound, or a
    /// recall proposal names a field class twice.
    InvalidFilters,
    /// Page, total, or scan bounds are zero or exceed policy, or a page bound
    /// exceeds the total bound.
    InvalidBounds,
    /// Current time was not supplied.
    MissingCurrentTime,
    /// Authority is absent, expired, or for another principal.
    AuthorityExpired,
    /// Authority does not permit the scope, sensitivity, fields, or query, or
    /// lists a scope or field class twice.
    AuthorityDenied,
    /// A requested valid-time interval is empty or reversed, or a scanned
    /// record's interval is reversed.
    InvalidTime,
    /// A continuation, in a request or in a plan given to scan or provenance,
    /// names no identity or does not bind this epoch, policy, filters, and
    /// ordering.
    StaleContinuation,
    /// Adapter returned more records than the bounded scan permits.
    ScanLimitExceeded,
    /// Adapter returned a duplicate artifact identity or repeated one of a
    /// record's available field classes, or a page passed back for its
    /// provenance names one record twice.
    DuplicateRecord,
    /// A recall request is not exactly constrained to the episode family.
    RecallExpansion,
    /// Provenance was supplied for a plan that did not request the provenance
    /// field class.
    ProvenanceNotRequested,
    /// The page came from another plan, or the provenance read does not bind
    /// the page's epoch, policy, filters, ordering, and boundary.
    StaleProvenance,
    /// Provenance does not name exactly the page's records, in page order.
    ProvenanceMismatch,
    /// A provenance edge does not end at its record, starts at it, or repeats.
    InvalidProvenance,
    /// One record carries more provenance edges than the core accepts.
    ProvenanceLimitExceeded,
}
