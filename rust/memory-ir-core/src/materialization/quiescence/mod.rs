//! Authority-bound fence, disable, and fallback state transitions.
//!
//! An accepted observation is scoped to its supplied adapter and snapshot.
//! It does not attest to training, rebuilding, promotion, or future authority.

mod model;
mod policy;

pub use model::{
    AuthorityFacts, AuthorizedDispatch, DispatchPlan, EffectResult, Error, Observation, Request,
    Scope, Session, Snapshot, Step,
};
pub use policy::{authorize, begin, observe};
