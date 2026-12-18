//! Bounded scalar cohort scoring of supplied measurements, never execution proof.
//!
//! The shell supplies actual probabilities to the pure measurement operation.
//! This core owns rounding policy, row matching, and exact integer totals.
//! Neither selecting a partition nor scoring data authorizes opening held-out data.

mod arithmetic;
mod comparison;
mod model;
mod pilot;

pub use arithmetic::{base_is_stable, measure, score, verdict};
pub use comparison::{Quality, Scored, Verdict};
pub use model::{ArmScore, Counts, Error, Measurement, Partition, Row};
pub use pilot::{
    admit_cohort, admit_dataset, explicit_probability, frozen_cohort, frozen_magnitude,
    nearest_retained, training_corpus, Cohort, CohortRow, Retained,
};

/// Frozen number of rows per evaluated partition: two families of eight rows.
pub const ROW_COUNT: usize = 16;
/// Ordered rows per frozen family: four negative then four positive offsets.
pub const ROWS_PER_FAMILY: usize = 8;
/// Unit denominator for one rounded squared probability error.
pub const BRIER_SCALE: u32 = 1_000_000;
/// Signed offsets per sign class within each frozen family.
pub const OFFSETS_PER_SIGN: u32 = 4;
/// Family stride of the frozen scalar magnitude rule.
pub const OFFSET_STRIDE: u32 = 8;
/// Exact denominator of the frozen scalar magnitude rule.
pub const MAGNITUDE_DENOMINATOR: f64 = 80.0;
/// Frozen training families. No held-out partition may include these.
pub const TRAINING_FAMILIES: [u8; 4] = [0, 2, 4, 6];
/// Largest accepted representation error of a frozen rational, in last place.
///
/// The frozen magnitudes are exact rationals. A binary64 value that crossed a
/// text transport cannot always reproduce the same final bit as the producer's
/// arithmetic, so the shell admits at most one unit in the last place of drift
/// and rejects anything larger.
pub const MAGNITUDE_ULP_BOUND: u64 = 1;
