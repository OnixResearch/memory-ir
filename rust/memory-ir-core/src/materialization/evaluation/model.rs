//! Frozen partition, measurement, and matched-row types.

/// Evaluation partition, not a permit to access its labels or outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Partition {
    /// Diagnostic families, never candidate selection or final evidence.
    Development,
    /// Candidate selection families, disjoint from training and final families.
    Selection,
    /// Final families; the shell must independently enforce the freeze gate.
    Final,
    /// Unrecognized or unselected partition. Scoring must reject it.
    Unknown,
}

impl Partition {
    /// Frozen ordered family identifiers; this performs no prediction.
    #[must_use]
    pub fn families(self) -> Option<[u8; 2]> {
        // Only explicit entries have a cohort. Unknown or future partitions
        // cannot inherit another partition's final-data access shape.
        [
            (Self::Development, [1, 3]),
            (Self::Selection, [5, 7]),
            (Self::Final, [8, 9]),
        ]
        .into_iter()
        .find(|(partition, _families)| *partition == self)
        .map(|(_partition, families)| families)
    }
}

/// Measurement from a probability adapter, not an authenticated prediction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Measurement {
    /// Actual probability is at least 0.5, before any rounding.
    pub positive: bool,
    /// Squared error rounded to millionths, half upwards, by `measure`.
    pub brier_millionths: u32,
}

/// One matched case. Labels must not reach an inference arm before prediction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Row {
    /// Frozen interval-stratum identity.
    pub family: u8,
    /// Magnitude offset, from one through four.
    pub offset_count: neural_stream_memory_ir_contracts_core::ItemCount,
    /// Negative rows precede positive rows within each family.
    pub positive_label: bool,
    /// Immutable base, measured on this same row.
    pub no_memory: Measurement,
    /// Nearest training scalar, with stable ordinal ties.
    pub explicit_memory: Measurement,
    /// Actual candidate inference, without access to the corpus.
    pub adapter: Measurement,
}

/// Exact counts; Brier is a sum, not an average or final-model training loss.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    /// Number of observed matched cases.
    pub cases: u32,
    /// Number of correct threshold decisions.
    pub correct: u32,
    /// Sum of per-row rounded Brier errors in millionths.
    pub brier_sum_millionths: u32,
}

/// Complete aggregate and family scores for a single arm.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ArmScore {
    /// Sixteen matched cases, including both families.
    pub total: Counts,
    /// Two ordered equal-sized family populations.
    pub families: [Counts; 2],
}

/// Malformed or unmatched measurement data, independent of execution authenticity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The rows differ from the partition's or the corpus's frozen row count,
    /// sixteen or thirty-two, checked before their contents.
    RowCount,
    /// Family, offset, label, or row order differs from the frozen partition.
    Cohort,
    /// A magnitude deviates from the frozen rational beyond the admitted bound.
    Magnitude,
    /// Rounded error lies outside the unit interval or contradicts the decision.
    Measurement,
    /// Probability is non-finite or outside the closed unit interval.
    Probability,
}
