//! Bounded query, accelerator, snapshot, and recall campaign.

mod adapter;
mod model;
mod render;
mod run;
mod sample;

pub use model::{CampaignOutput, CaseRow};
pub use run::evaluate_campaign;
