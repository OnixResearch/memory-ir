//! Bounded deterministic retention campaign.

mod adapter;
mod controls;
mod model;
mod outcomes;
mod run;
mod sample;
#[cfg(test)]
pub(super) mod test_support;

pub use model::{CampaignOutput, CaseRow};
pub use run::evaluate_campaign;
