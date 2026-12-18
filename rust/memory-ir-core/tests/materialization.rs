#[path = "materialization/build/authority.rs"]
mod build_authority;
#[path = "materialization/build/bindings.rs"]
mod build_bindings;
#[path = "materialization/build/contents.rs"]
mod build_contents;
#[path = "materialization/build/context.rs"]
mod build_context;
#[path = "materialization/build/fixtures.rs"]
mod build_fixtures;
#[path = "materialization/build/linkage.rs"]
mod build_linkage;
#[path = "materialization/build/observations.rs"]
mod build_observations;
#[path = "materialization/acquisition.rs"]
mod consumption;
#[cfg(test)]
#[path = "materialization/evaluation/controls.rs"]
mod evaluation;
#[cfg(test)]
#[path = "materialization/evaluation/cohort.rs"]
mod evaluation_controls;
#[path = "materialization/fixtures.rs"]
mod fixtures;
#[path = "materialization/manifests.rs"]
mod manifests;
#[cfg(test)]
#[path = "materialization/numerics.rs"]
mod numerics;
#[path = "materialization/probes.rs"]
mod permission_edges;
#[path = "materialization/quiescence.rs"]
mod quiescence;
#[path = "materialization/remediation.rs"]
mod remediation;
#[path = "materialization/routing/boundaries.rs"]
mod route_boundaries;
#[path = "materialization/routing/decisions.rs"]
mod route_cases;
#[path = "materialization/routing/fixtures.rs"]
mod route_fixtures;
#[path = "materialization/training/admission.rs"]
mod training_admission;
#[cfg(test)]
#[path = "materialization/training/execution.rs"]
mod training_execution;
#[path = "materialization/training/fixtures.rs"]
mod training_fixtures;
#[path = "materialization/training/metadata.rs"]
mod training_metadata;
#[path = "materialization/training/readiness.rs"]
mod training_readiness;
#[cfg(test)]
#[path = "materialization/training/refresh.rs"]
mod training_refresh;
