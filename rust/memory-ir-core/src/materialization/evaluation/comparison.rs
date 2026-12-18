//! Opaque scored batches and the bounded comparison verdict.

/// Opaque scored batch. Construction requires complete ordered input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Scored {
    pub(super) partition: super::Partition,
    pub(super) arms: [super::ArmScore; 3],
}

impl Scored {
    /// Partition actually validated; does not prove chronology or source freeze.
    #[must_use]
    pub const fn partition(&self) -> super::Partition {
        self.partition
    }

    /// Base, explicit-memory, and adapter scores, in that order.
    #[must_use]
    pub const fn arms(&self) -> &[super::ArmScore; 3] {
        &self.arms
    }

    /// Compare only quality measurements, not cost, privacy, safety, or authority.
    #[must_use]
    pub fn adapter_quality(&self) -> Quality {
        debug_assert_eq!(super::ROW_COUNT, 16);
        let baseline = self.arms[1];
        let candidate = self.arms[2];
        let is_correct_non_regression = candidate.total.correct >= baseline.total.correct
            && candidate.families.iter().zip(baseline.families).all(
                |(candidate_family, baseline_family)| {
                    candidate_family.correct >= baseline_family.correct
                },
            );
        let is_brier_non_regression = candidate.total.brier_sum_millionths
            <= baseline.total.brier_sum_millionths
            && candidate.families.iter().zip(baseline.families).all(
                |(candidate_family, baseline_family)| {
                    candidate_family.brier_sum_millionths <= baseline_family.brier_sum_millionths
                },
            );
        debug_assert_eq!(candidate.total.cases, baseline.total.cases);
        Quality {
            correct_non_regression: is_correct_non_regression,
            brier_non_regression: is_brier_non_regression,
            aggregate_correct_gain: is_correct_non_regression
                && candidate.total.correct > baseline.total.correct,
            aggregate_brier_gain: is_brier_non_regression
                && candidate.total.brier_sum_millionths < baseline.total.brier_sum_millionths,
        }
    }
}

/// Separate comparable quality relations. No variant grants promotion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quality {
    /// No aggregate or individual-family threshold-correctness regression.
    pub correct_non_regression: bool,
    /// No aggregate or individual-family Brier regression.
    pub brier_non_regression: bool,
    /// Strict aggregate correctness gain with no family correctness regression.
    pub aggregate_correct_gain: bool,
    /// Strict aggregate Brier gain with no family Brier regression.
    pub aggregate_brier_gain: bool,
}

/// Bounded comparison verdict. No variant promotes, loads, or routes weights.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// A strict declared-metric gain over explicit memory with no regression.
    AdapterBenefit,
    /// No strict benefit survived the frozen quality comparison.
    NoAdapterBenefit,
    /// A base or family regression forbids any adapter benefit claim.
    AdapterRejected,
}
