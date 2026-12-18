//! Per-request routing policy. Loading weights never grants effect authority.
mod model;
mod policy;
mod result;
pub use result::{observe, Observation};

pub use model::{Authority, Decision, Evidence, Fallback, Permit, Reason, Request, Scope, Target};
pub use policy::decide;
