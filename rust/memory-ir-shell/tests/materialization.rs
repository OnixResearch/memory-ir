#[path = "materialization/build/access.rs"]
mod access;
#[path = "materialization/adapter.rs"]
mod adapter;
#[path = "materialization/build/cohort.rs"]
mod cohort;
#[path = "materialization/intake/acquisition.rs"]
mod consumption;
#[cfg(unix)]
#[path = "materialization/intake/filesystem.rs"]
mod disk_cases;
#[cfg(unix)]
#[cfg(test)]
#[path = "materialization/intake/temporary.rs"]
mod disk_fixture;
#[path = "materialization/fixtures.rs"]
mod fixtures;
#[path = "materialization/flow.rs"]
mod flow;
#[cfg(test)]
#[cfg(unix)]
#[path = "materialization/native/context.rs"]
mod host_context;
#[cfg(test)]
#[cfg(unix)]
#[path = "materialization/native/controls.rs"]
mod host_controls;
#[cfg(test)]
#[cfg(unix)]
#[path = "materialization/native/edges.rs"]
mod host_edges;
#[cfg(test)]
#[cfg(unix)]
#[path = "materialization/native/fixture.rs"]
mod host_fixture;
#[path = "materialization/intake/context.rs"]
mod load_context;
#[path = "materialization/build/fixture.rs"]
mod native_fixture;
#[path = "materialization/owner.rs"]
mod owner;
#[path = "materialization/pilot/mod.rs"]
mod pilot;
#[cfg(test)]
#[path = "materialization/scalar/formats.rs"]
mod product_formats;
#[cfg(test)]
#[path = "materialization/scalar/linkage.rs"]
mod product_linkage;
#[cfg(test)]
#[path = "materialization/intake/staging.rs"]
mod read_fixture;
#[path = "materialization/build/reports.rs"]
mod reports;
#[cfg(test)]
#[cfg(target_os = "linux")]
#[path = "materialization/native/reservation.rs"]
mod reservation_cases;
#[cfg(test)]
#[cfg(target_os = "linux")]
#[path = "materialization/native/restart.rs"]
mod reservation_restart;
#[path = "materialization/routing/dispatch.rs"]
mod route_dispatch;
#[path = "materialization/routing/fixture.rs"]
mod route_fixture;
#[cfg(test)]
#[path = "materialization/scalar/lowering/controls.rs"]
mod scalar_lowering;
#[path = "materialization/build/scope.rs"]
mod scope_cases;
#[path = "materialization/seal.rs"]
mod seal;
#[path = "materialization/authority.rs"]
mod seal_fixture;
#[path = "materialization/training/codec.rs"]
mod training_encoding;
#[cfg(test)]
#[path = "materialization/training/execution.rs"]
mod training_execution;
#[path = "../../memory-ir-core/tests/materialization/training/fixtures.rs"]
mod training_fixtures;
#[path = "materialization/training/flow.rs"]
mod training_flow;
#[path = "../../memory-ir-core/tests/materialization/training/metadata.rs"]
mod training_metadata;
#[path = "materialization/build/wire.rs"]
mod transport;
