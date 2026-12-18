//! Bounded deterministic disaster-recovery drill campaign.

mod adapter;
mod controls;
mod model;
mod outcomes;
#[cfg(test)]
mod retries;
mod run;
mod sample;

pub use model::{CampaignOutput, CaseRow};
pub use run::evaluate_campaign;
