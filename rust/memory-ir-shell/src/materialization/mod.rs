//! Parametric adapter quiescence application and exact authority adapter.
//!
//! Concrete effect adapters belong at the composition root. This module does
//! not discover services, load tensors, rebuild adapters, or grant promotion.

mod descriptor;
mod flow;
mod observation;
mod ports;
mod seal;

pub mod build;
pub mod fixture;
pub mod reuse;
pub mod routing;
pub mod scalar;
pub mod training;

pub use descriptor::{binding_identity, operation_identity};
pub use flow::{Attempt, Failure, execute_next};
pub use ports::{
    ArmKind, AuthorityPort, CohortObservation, DatasetObservation, DatasetPort, DisablePort,
    EvaluationRequest, EvaluatorPort, FallbackPort, PortFailure, ProductRole, RebuildObservation,
    RebuildPort, RebuildRequest, RouteFencePort, ServedProduct, TensorParameters, TensorStorePort,
    WrittenProduct,
};
pub use seal::{BindingFailure, BindingRequest, CurrentFacts, bind_animus_authority};
