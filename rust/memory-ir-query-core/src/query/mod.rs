//! Pure epoch-bound repository query, recall, paging, and accelerator policy.
//!
//! The core receives every repository record, time, identity, authority,
//! filter, budget, and continuation fact explicitly. It performs no storage,
//! index, cache, network, clock, hashing, or receipt effect.
//!
//! Experience recall is an admission predicate over an already authorized
//! request: `plan_recall` rejects a proposal that would expand scope,
//! sensitivity, or fields and then returns the request's own plan. Filter
//! identities are caller-supplied, so a narrower proposal is never substituted
//! for the request's filters; a caller that needs a narrower byte-level result
//! binds that filter set, with its own identity, in the request.
//!
//! Like every field value, provenance is read by the caller after a page is
//! selected. When a plan requests it, `provenance` checks that read against
//! the page: each returned record's recorded dependency edges, bound to the
//! page's epoch.

mod acceleration;
mod issue;
mod model;
mod planning;
mod provenance;
mod selection;

pub use acceleration::{compare, Candidate, Decision, Fallback, Kind};
pub use issue::Error;
pub use model::{
    AuthorityFacts, Binding, Bounds, Continuation, ContinuationDraft, Exclusion, ExclusionReason,
    Field, Filters, Page, Plan, Policy, RecallProposal, Record, Request,
};
pub use planning::{plan, plan_recall};
pub use provenance::{provenance, Provenance, MAX_PROVENANCE_EDGES};
pub use selection::scan;
