//! Deterministic shell fixture for payload projection and migration-plan evidence.
//!
//! The fixture supplies explicit identities and policy facts to the functional
//! core. It observes only in-memory decisions and projections. It performs no
//! persistence, migration, execution, or promotion effect.

mod model;
mod run;
mod sample;

pub use model::{CompatibilityFixture, FamilyFixtureRow, MigrationFixture, PayloadFixtureOutput};
pub use run::evaluate;

#[cfg(test)]
mod tests;
