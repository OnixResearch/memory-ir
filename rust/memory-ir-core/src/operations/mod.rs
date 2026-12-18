//! Pure memory-compiler deployment policy.
//!
//! This core decides over caller-supplied facts only: the reviewed deployment
//! profile (service topology, host placement, trust map, network paths, and
//! effect ceilings), exact service identity admission, protected-effect
//! authority under external key custody and fresh revocation, canary traffic
//! admission and verified-predecessor rollback, bounded redacted observation
//! export, operator incident-action admission, indicator thresholds, and the
//! required conformance roster. Credentials, key material, signing, hosts,
//! clocks, hashing, adapters, and receipts remain in shells. Deployment
//! success, process health, and metrics grant no authority here.

mod coverage;
mod custody;
mod incident;
mod measures;
mod observation;
mod rollout;
mod startup;

pub use coverage::{require_controls, Control, CONTROLS};
pub use custody::{
    admit_protected, AuthorityDenial, AuthorityPolicy, Claim, Credential, Feed, KeyFacts, KeyState,
    Permit, Revocation,
};
pub use incident::{
    admit_action, settle, Action, ActionDenial, ActionPlan, ActionRequest, Capability, Execution,
    Role, Roster, Standing, ACTIONS,
};
pub use measures::{breaches, Indicator, Sample, Thresholds};
pub use observation::{
    admit_record, Bounds, Export, ExportRefusal, Field, Record, Sensitivity, Signal,
};
pub use rollout::{
    disable_route, plan_rollback, select_traffic, Canary, Expansion, Gate, GateResult, Predecessor,
    Release, ReleaseKind, Rollback, RollbackDenial, RollbackPlan, Routes, Traffic, TrafficDenial,
    GATES,
};
pub use startup::{
    admit_traffic, compose, is_permitted, Binding, Ceilings, Component, CompositionError,
    Deployment, Effect, Identities, Join, Link, Mismatch, Profile, Selection, Service, Trust,
    COMPONENTS, SERVICES,
};

pub use rollout::settle_rollback;

/// Return whether an identity is the all-zero placeholder.
#[must_use]
pub fn is_unbound(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}
