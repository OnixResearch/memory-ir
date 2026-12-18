//! Pure measurement, rounding, exact totals, and the bounded verdict.

/// Convert an observed probability to separate correctness and calibration facts.
///
/// The label is evaluator-only data. This operation performs no prediction and
/// does not establish that a model produced the supplied probability.
// r[impl parametric_memory.evaluation]
pub fn measure(probability: f64, positive_label: bool) -> Result<super::Measurement, super::Error> {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(super::Error::Probability);
    }
    let target = f64::from(u32::from(positive_label));
    let error = probability - target;
    let scaled = error * error * f64::from(super::BRIER_SCALE);
    // Unit-interval admission bounds this nonnegative conversion to 0..=1e6.
    // Truncation after adding one half implements the declared rounding rule.
    debug_assert!((0.0..=f64::from(super::BRIER_SCALE)).contains(&scaled));
    assert!(scaled >= 0.0);
    let result = super::Measurement {
        positive: probability >= 0.5,
        brier_millionths: (scaled + 0.5) as u32,
    };
    debug_assert!(result.brier_millionths <= super::BRIER_SCALE);
    check_measurement(result, positive_label)?;
    Ok(result)
}

/// Validate the complete frozen shape, then score all three arms identically.
// r[impl parametric_memory.evaluation]
pub fn score(
    partition: super::Partition,
    rows: &[super::Row],
) -> Result<super::Scored, super::Error> {
    if rows.len() != super::ROW_COUNT {
        return Err(super::Error::RowCount);
    }
    let families = partition.families().ok_or(super::Error::Cohort)?;
    let mut result = super::Scored {
        partition,
        arms: [super::ArmScore::default(); 3],
    };
    for (ordinal, row) in rows.iter().enumerate() {
        let family = ordinal / 8;
        if row.family != families[family]
            || row.offset_count.items() != [1, 2, 3, 4][ordinal % 4]
            || row.positive_label != (ordinal % 8 >= 4)
        {
            return Err(super::Error::Cohort);
        }
        let measurements = [row.no_memory, row.explicit_memory, row.adapter];
        for (arm, measurement) in result.arms.iter_mut().zip(measurements) {
            check_measurement(measurement, row.positive_label)?;
            arm.total = add(arm.total, measurement, row.positive_label);
            arm.families[family] = add(arm.families[family], measurement, row.positive_label);
        }
    }
    debug_assert_eq!(result.arms[0].total.cases, 16);
    debug_assert_eq!(result.arms[2].families[1].cases, 8);
    Ok(result)
}

/// Reject one measurement that contradicts its own decision or the unit bound.
const fn check_measurement(value: super::Measurement, label: bool) -> Result<(), super::Error> {
    if value.brier_millionths > super::BRIER_SCALE {
        return Err(super::Error::Measurement);
    }
    let is_correct = value.positive == label;
    // Rounding permits 250000 on either side of the threshold. It does not
    // permit a correct decision above that value or a wrong one below it.
    if (is_correct && value.brier_millionths > super::BRIER_SCALE / 4)
        || (!is_correct && value.brier_millionths < super::BRIER_SCALE / 4)
    {
        return Err(super::Error::Measurement);
    }
    Ok(())
}

/// Add one measurement to exact counts. Saturation is unreachable at 16 rows.
const fn add(counts: super::Counts, value: super::Measurement, label: bool) -> super::Counts {
    let result = super::Counts {
        cases: counts.cases.saturating_add(1),
        correct: counts
            .correct
            .saturating_add(if value.positive == label { 1 } else { 0 }),
        brier_sum_millionths: counts
            .brier_sum_millionths
            .saturating_add(value.brier_millionths),
    };
    debug_assert!(result.cases <= 16);
    debug_assert!(result.correct <= result.cases);
    result
}

/// Frozen immutable-base observation: an unmodified base scores eight of
/// sixteen held-out rows, four in each family, with a total Brier error of four
/// units, a quarter unit per row on average.
///
/// Only those totals and the per-family correct counts are checked: error moved
/// between rows or between families, keeping the total and the correct counts,
/// still passes.
#[must_use]
pub fn base_is_stable(scored: &super::Scored) -> bool {
    let base = scored.arms[0];
    let expected_cases = u32::try_from(super::ROW_COUNT).unwrap_or(0);
    let expected_correct = expected_cases / 2;
    let expected_brier = super::BRIER_SCALE.saturating_mul(expected_cases) / 4;
    let is_stable = base.total.cases == expected_cases
        && base.total.correct == expected_correct
        && base.total.brier_sum_millionths == expected_brier
        && base
            .families
            .iter()
            .all(|family| family.correct == super::OFFSETS_PER_SIGN);
    debug_assert!(expected_cases > 0);
    debug_assert!(expected_brier > 0);
    is_stable
}

/// Compare only the complete frozen quality relations. Cost, privacy,
/// interference, replay, and authority remain separate shell observations.
///
/// A gain counts only with its own non-regression, as `adapter_quality`
/// reports it, so a Brier gain beside a Brier regression is no benefit.
// r[impl parametric_memory.evaluation]
#[must_use]
pub fn verdict(quality: super::Quality, is_base_stable: bool) -> super::Verdict {
    if !is_base_stable || !quality.correct_non_regression {
        return super::Verdict::AdapterRejected;
    }
    // Correctness non-regression is already required above.
    if quality.aggregate_correct_gain
        || (quality.aggregate_brier_gain && quality.brier_non_regression)
    {
        super::Verdict::AdapterBenefit
    } else {
        super::Verdict::NoAdapterBenefit
    }
}
