//! Frozen cohort, explicit-memory, and bounded verdict controls.

pub use neural_stream_memory_ir_contracts_core::ItemCount;
pub use neural_stream_memory_ir_core::materialization::evaluation::*;

/// Frozen offsets in admission order.
const STEPS: [u32; 4] = [1, 2, 3, 4];
/// Frozen family list of the training corpus.
const FAMILIES: [u8; 4] = [0, 2, 4, 6];
/// Rows per frozen family.
const PER_FAMILY: usize = 8;

fn item(step: u32) -> ItemCount {
    ItemCount::from_items(u64::from(step))
}

fn magnitude(family: u8, step: u32) -> f64 {
    frozen_magnitude(family, item(step))
}

fn measured(probability: f64, label: bool) -> Measurement {
    measure(probability, label).expect("bounded probability")
}

fn label_of(row: &CohortRow) -> f64 {
    f64::from(u32::from(row.positive_label))
}

/// A wrong answer that still satisfies the unit-interval measurement bound.
fn flipped(row: &CohortRow) -> f64 {
    f64::from(u32::from(!row.positive_label))
}

fn rows_with(
    partition: Partition,
    base: impl Fn(&CohortRow) -> f64,
    explicit: impl Fn(&CohortRow) -> f64,
    adapter: impl Fn(&CohortRow) -> f64,
) -> Vec<Row> {
    let cohort = frozen_cohort(partition).expect("frozen cohort");
    let rows: Vec<Row> = cohort
        .rows()
        .iter()
        .map(|row| Row {
            family: row.family,
            offset_count: row.offset,
            positive_label: row.positive_label,
            no_memory: measured(base(row), row.positive_label),
            explicit_memory: measured(explicit(row), row.positive_label),
            adapter: measured(adapter(row), row.positive_label),
        })
        .collect();
    assert_eq!(rows.len(), ROW_COUNT);
    debug_assert_eq!(cohort.rows().len(), rows.len());
    rows
}

#[test]
fn corpus_follows_one_magnitude_rule() {
    let corpus = training_corpus();
    assert_eq!(corpus.len(), 32);
    assert_eq!(TRAINING_FAMILIES, FAMILIES);
    assert_eq!(admit_dataset(&corpus).map(|rows| rows.len()), Ok(32));
    for (index, family) in FAMILIES.iter().enumerate() {
        let start = index.saturating_mul(PER_FAMILY);
        let block = &corpus[start..start.saturating_add(PER_FAMILY)];
        assert!(block.iter().all(|row| row.family == *family));
        assert!(block[..4].iter().all(|row| !row.positive_label));
        assert!(block[4..].iter().all(|row| row.positive_label));
        for (position, step) in STEPS.iter().enumerate() {
            let expected = magnitude(*family, *step);
            let negative = block[position];
            let positive = block[position.saturating_add(4)];
            assert_eq!(negative.offset.items(), u64::from(*step));
            assert_eq!(negative.scalar, -expected);
            assert_eq!(positive.scalar, expected);
            // The declared rule is (8f + j) / 80, so a frozen value must scale
            // back to its exact stratum index.
            assert_eq!(
                (expected * MAGNITUDE_DENOMINATOR).round(),
                f64::from(*family) * 8.0 + f64::from(*step)
            );
        }
    }
    assert_eq!(frozen_cohort(Partition::Unknown), Err(Error::Cohort));
}

// Only offsets one through four are frozen. Zero, five, nine and offsets far
// past the bound give a non-finite value instead of a magnitude that could be
// mistaken for frozen: offset nine of family zero would equal offset one of
// family one.
#[test]
fn magnitudes_exist_only_for_frozen_offsets() {
    for family in [0, 1, 9] {
        for step in STEPS {
            assert_eq!(
                magnitude(family, step),
                (f64::from(family) * 8.0 + f64::from(step)) / MAGNITUDE_DENOMINATOR
            );
        }
        for offset in [0, 5, 9, u64::from(u32::MAX), u64::from(u32::MAX) + 1] {
            let value = frozen_magnitude(family, ItemCount::from_items(offset));
            assert!(value.is_nan(), "family {family} offset {offset}: {value}");
        }
    }
}

#[test]
fn held_out_families_are_disjoint_from_training() {
    for (name, partition) in [
        ("development", Partition::Development),
        ("selection", Partition::Selection),
        ("final", Partition::Final),
    ] {
        let cohort = frozen_cohort(partition).expect("frozen partition");
        assert_eq!(cohort.rows().len(), ROW_COUNT, "{name}");
        assert_eq!(cohort.partition(), partition);
        let families = partition.families().expect("known families");
        for (index, family) in families.iter().enumerate() {
            let start = index.saturating_mul(PER_FAMILY);
            let block = &cohort.rows()[start..start.saturating_add(PER_FAMILY)];
            assert!(block.iter().all(|row| row.family == *family), "{name}");
        }
        assert!(
            cohort
                .rows()
                .iter()
                .all(|row| !TRAINING_FAMILIES.contains(&row.family)),
            "{name}"
        );
    }
}

#[test]
fn corpus_rows_reject_changed_shape_or_magnitude() {
    let corpus = training_corpus();
    let mut reordered = corpus.clone();
    reordered.swap(0, 4);
    assert_eq!(admit_dataset(&reordered), Err(Error::Cohort));
    let mut relabelled = corpus.clone();
    relabelled[0].positive_label = true;
    assert_eq!(admit_dataset(&relabelled), Err(Error::Cohort));
    let mut moved = corpus.clone();
    moved[0].family = 1;
    assert_eq!(admit_dataset(&moved), Err(Error::Cohort));
    let mut drifted = corpus.clone();
    drifted[0].scalar += 1e-6;
    assert_eq!(admit_dataset(&drifted), Err(Error::Magnitude));
    let mut one_ulp = corpus.clone();
    one_ulp[0].scalar = f64::from_bits(one_ulp[0].scalar.to_bits().saturating_add(1));
    assert!(admit_dataset(&one_ulp).is_ok());
    let mut two_ulps = corpus.clone();
    two_ulps[0].scalar = f64::from_bits(two_ulps[0].scalar.to_bits().saturating_add(2));
    assert_eq!(admit_dataset(&two_ulps), Err(Error::Magnitude));
    let mut short = corpus;
    short.pop();
    assert_eq!(admit_dataset(&short), Err(Error::RowCount));
}

#[test]
fn held_out_rows_reject_changed_shape_or_sign() {
    let rows = frozen_cohort(Partition::Final).expect("frozen final cohort");
    let mut changed = rows.rows().to_vec();
    changed[0].family = 1;
    assert_eq!(admit_cohort(Partition::Final, &changed), Err(Error::Cohort));
    let mut flipped_sign = rows.rows().to_vec();
    flipped_sign[0].scalar = -flipped_sign[0].scalar;
    assert_eq!(
        admit_cohort(Partition::Final, &flipped_sign),
        Err(Error::Magnitude)
    );
    for count in [ROW_COUNT - 1, ROW_COUNT + 1] {
        let mut wrong_count = rows.rows().to_vec();
        wrong_count.truncate(count);
        if count > rows.rows().len() {
            wrong_count.push(rows.rows()[0]);
        }
        assert_eq!(
            admit_cohort(Partition::Final, &wrong_count),
            Err(Error::RowCount),
            "row count {count}"
        );
    }
    for wrong in [Partition::Unknown, Partition::Development] {
        assert_eq!(admit_cohort(wrong, rows.rows()), Err(Error::Cohort));
    }
}

#[test]
fn implicit_arm_keeps_stable_ordinal_ties() {
    let corpus = training_corpus();
    // Zero is exactly as close to the first negative row as to its positive
    // mirror, so the earlier frozen row must win.
    let tie = nearest_retained(&corpus, 0.0).expect("nearest retained");
    assert_eq!(tie.family, corpus[0].family);
    assert_eq!(tie.scalar, corpus[0].scalar);
    assert_eq!(
        (corpus[0].scalar - 0.0).abs(),
        (corpus[4].scalar - 0.0).abs()
    );
    for row in &corpus {
        assert_eq!(nearest_retained(&corpus, row.scalar), Ok(*row));
    }
    let lowest = nearest_retained(&corpus, -99.0).expect("nearest retained");
    let highest = nearest_retained(&corpus, 99.0).expect("nearest retained");
    assert!(lowest.scalar < 0.0);
    assert!(highest.scalar > 0.0);
    assert_eq!(lowest.scalar, -highest.scalar);
}

#[test]
fn implicit_arm_rejects_unusable_queries() {
    let corpus = training_corpus();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(nearest_retained(&corpus, value), Err(Error::Probability));
    }
    assert_eq!(nearest_retained(&[], 0.0), Err(Error::RowCount));
}

// The explicit-memory arm answers only from a corpus that admission accepts: a
// reordered, relabelled, mis-sized, held-out or out-of-tolerance corpus is
// refused with the error admit_dataset returns, while the canonical corpus and a
// one-ULP drift that admission accepts still answer.
#[test]
fn implicit_arm_refuses_a_corpus_that_admission_refuses() {
    let corpus = training_corpus();
    let query = corpus[10].scalar;
    assert_eq!(nearest_retained(&corpus, query), Ok(corpus[10]));
    let mut one_ulp = corpus.clone();
    one_ulp[0].scalar = f64::from_bits(one_ulp[0].scalar.to_bits().saturating_add(1));
    assert_eq!(nearest_retained(&one_ulp, query), Ok(corpus[10]));
    let held_out = frozen_cohort(Partition::Final)
        .expect("frozen final cohort")
        .rows()[4];
    let mut cases = Vec::new();
    let mut swapped = corpus.clone();
    swapped.swap(0, 4);
    cases.push((swapped, Error::Cohort));
    let mut relabelled = corpus.clone();
    relabelled[0].positive_label = true;
    cases.push((relabelled, Error::Cohort));
    let mut mixed = corpus.clone();
    mixed[31] = held_out;
    cases.push((mixed, Error::Cohort));
    for scalar in [
        f64::NAN,
        f64::INFINITY,
        0.0,
        -corpus[0].scalar,
        f64::from_bits(corpus[0].scalar.to_bits().saturating_add(2)),
    ] {
        let mut changed = corpus.clone();
        changed[0].scalar = scalar;
        cases.push((changed, Error::Magnitude));
    }
    let mut short = corpus.clone();
    short.pop();
    cases.push((short, Error::RowCount));
    let mut long = corpus.clone();
    long.push(corpus[31]);
    cases.push((long, Error::RowCount));
    for (changed, error) in cases {
        assert_eq!(admit_dataset(&changed), Err(error));
        assert_eq!(nearest_retained(&changed, query), Err(error));
    }
}

#[test]
fn implicit_arm_stays_inside_the_retained_corpus() {
    let corpus = training_corpus();
    for partition in [
        Partition::Development,
        Partition::Selection,
        Partition::Final,
    ] {
        let cohort = frozen_cohort(partition).expect("frozen partition");
        for row in cohort.rows() {
            let answer = nearest_retained(&corpus, row.scalar).expect("nearest retained");
            assert!(corpus.contains(&answer));
        }
    }
}

// The explicit-memory probability is the answer's label and reads nothing else,
// so debug and release builds return the same value for any row, including one
// whose scalar admission would refuse.
#[test]
fn explicit_probability_reads_only_the_label() {
    let corpus = training_corpus();
    for row in [corpus[0], corpus[4]] {
        let expected = label_of(&row);
        assert_eq!(explicit_probability(row), expected);
        for scalar in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let changed = CohortRow { scalar, ..row };
            assert_eq!(explicit_probability(changed), expected);
        }
    }
}

#[test]
fn verdict_separates_benefit_from_base_drift() {
    // Every arm returns the immutable base answer: no strict gain is possible.
    let flat = score(
        Partition::Final,
        &rows_with(Partition::Final, |_row| 0.5, |_row| 0.5, |_row| 0.5),
    )
    .expect("scored");
    assert!(base_is_stable(&flat));
    assert_eq!(
        verdict(flat.adapter_quality(), base_is_stable(&flat)),
        Verdict::NoAdapterBenefit
    );

    // A correct explicit arm against an equally correct adapter stays neutral.
    let tied = score(
        Partition::Final,
        &rows_with(Partition::Final, |_row| 0.5, label_of, label_of),
    )
    .expect("scored");
    assert_eq!(tied.arms()[1].total.correct, 16);
    assert_eq!(tied.arms()[2].total.correct, 16);
    assert_eq!(
        verdict(tied.adapter_quality(), base_is_stable(&tied)),
        Verdict::NoAdapterBenefit
    );

    // A strict correctness gain with no family regression selects the adapter.
    let gained = score(
        Partition::Final,
        &rows_with(
            Partition::Final,
            |_row| 0.5,
            |row| {
                if row.offset.items() <= 2 {
                    flipped(row)
                } else {
                    label_of(row)
                }
            },
            label_of,
        ),
    )
    .expect("scored");
    assert!(gained.adapter_quality().correct_non_regression);
    assert!(gained.adapter_quality().aggregate_correct_gain);
    assert_eq!(
        verdict(gained.adapter_quality(), base_is_stable(&gained)),
        Verdict::AdapterBenefit
    );

    // A base that no longer returns its frozen answers forbids any claim.
    let drifted_base = score(
        Partition::Final,
        &rows_with(Partition::Final, |_row| 0.9, label_of, label_of),
    )
    .expect("scored");
    assert!(!base_is_stable(&drifted_base));
    assert_eq!(
        verdict(
            drifted_base.adapter_quality(),
            base_is_stable(&drifted_base)
        ),
        Verdict::AdapterRejected
    );
}

#[test]
fn verdict_rejects_a_hidden_family_regression() {
    let regressed = score(
        Partition::Final,
        &rows_with(
            Partition::Final,
            |_row| 0.5,
            |row| {
                if row.family == 9 && row.offset.items() <= 2 {
                    flipped(row)
                } else {
                    label_of(row)
                }
            },
            |row| {
                if row.family == 8 && row.offset.items() == 1 {
                    flipped(row)
                } else {
                    label_of(row)
                }
            },
        ),
    )
    .expect("scored");
    assert!(regressed.arms()[2].total.correct > regressed.arms()[1].total.correct);
    assert!(!regressed.adapter_quality().correct_non_regression);
    assert_eq!(
        verdict(regressed.adapter_quality(), base_is_stable(&regressed)),
        Verdict::AdapterRejected
    );
}

// Without a correctness regression, a strict correctness gain alone or a strict
// calibration gain alone is an adapter benefit; neither gain is no benefit.
#[test]
fn either_aggregate_gain_alone_is_an_adapter_benefit() {
    let quality = |aggregate_correct_gain, aggregate_brier_gain| Quality {
        correct_non_regression: true,
        brier_non_regression: true,
        aggregate_correct_gain,
        aggregate_brier_gain,
    };
    assert_eq!(verdict(quality(true, false), true), Verdict::AdapterBenefit);
    assert_eq!(verdict(quality(false, true), true), Verdict::AdapterBenefit);
    assert_eq!(
        verdict(quality(false, false), true),
        Verdict::NoAdapterBenefit
    );
}

// A calibration gain counts only together with Brier non-regression, as
// adapter_quality reports it: a Quality claiming a strict Brier gain beside a
// Brier regression is no adapter benefit, while the same gain without the
// regression is one.
#[test]
fn a_brier_gain_beside_a_brier_regression_is_no_benefit() {
    let consistent = Quality {
        correct_non_regression: true,
        brier_non_regression: true,
        aggregate_correct_gain: false,
        aggregate_brier_gain: true,
    };
    assert_eq!(verdict(consistent, true), Verdict::AdapterBenefit);
    let contradictory = Quality {
        brier_non_regression: false,
        ..consistent
    };
    assert_eq!(verdict(contradictory, true), Verdict::NoAdapterBenefit);
}

// The offset is part of the frozen row: a cohort whose row keeps the family,
// label and magnitude but moves its stratum offset is a substitution.
#[test]
fn held_out_rows_reject_a_changed_offset() -> Result<(), Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;

    let rows = frozen_cohort(Partition::Final).expect("frozen final cohort");
    let mut moved = rows.rows().to_vec();
    let current = moved[0].offset.items();
    let shifted = if current == 1 { 2 } else { current - 1 };
    moved[0].offset = ItemCount::from_items(shifted);
    assert_eq!(admit_cohort(Partition::Final, &moved), Err(Error::Cohort));
    Ok(())
}
