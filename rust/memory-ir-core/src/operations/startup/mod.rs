//! Deployment composition and exact service identity admission.

mod assembly;
mod drift;
mod topology;

pub use assembly::is_permitted;
pub use drift::{admit_traffic, Component, Join, Mismatch, COMPONENTS};
pub use topology::{
    compose, Binding, Ceilings, CompositionError, Deployment, Effect, Identities, Link, Profile,
    Selection, Service, Trust, SERVICES,
};
