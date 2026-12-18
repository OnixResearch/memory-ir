//! Matched-arm selection, cost scope, progress evidence, and necessity controls.

mod accounting;
mod controls;
mod learning;
mod ranking;

pub use accounting::{recurrent_cost, Cost, CostScope, RecurrentCost};
pub use controls::{
    classify_necessity, tally_actions, ActionTally, MemoryState, NecessityObservation,
    NecessityVerdict,
};
pub use learning::{
    assess_progress, Comparison, Measurement, MeasurementSource, ProgressDeclaration,
    ProgressRejection, ProgressSignal, ProgressVerdict,
};
pub use ranking::{
    select_arm, ArmKind, ArmResult, Ineligibility, IneligibleArm, MatchedContract, RankedArm,
    Selection, SelectionProtocol, ARM_KINDS,
};
