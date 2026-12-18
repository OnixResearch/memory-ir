mod controls;
/// Transport rows and normalized observations for shared fixtures.
pub mod model;
mod run;

/// Map a shared JSON suite into the core and return normalized observations.
pub fn execute_suite(suite: &model::Suite) -> Result<Vec<model::Observation>, model::Error> {
    run::execute(suite)
}

/// Execute direct controls without a transport provider or store.
pub fn evaluate_controls() -> Result<model::ControlObservation, model::Error> {
    controls::evaluate()
}
