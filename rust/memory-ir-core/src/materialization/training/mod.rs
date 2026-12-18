//! Bounded pre-training requests with late-bound tensor outputs.
//!
//! Plans do not authorize execution. The separate execution module admits only
//! current execution-purpose facts; it does not perform or attest an effect.

mod admission;
/// Separate current execution admission, never a planning or read grant.
pub mod execution;
mod model;
mod planning;

pub use admission::admit;
pub use model::{
    BuildBinding, Draft, Error, Inputs, Limits, OutputContract, Policy, Request, Service, Services,
};
pub use planning::{plan, Plan, Readiness};

impl From<super::Error> for Error {
    fn from(error: super::Error) -> Self {
        Self::Input(error)
    }
}
