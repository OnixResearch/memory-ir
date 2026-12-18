//! Invented development measurements only. No inference or held-out outcomes.
#[path = "fixture.rs"]
mod fixture;

// r[verify parametric_memory.evaluation]
#[test]
fn complete_rows_keep_exact_counts_and_equal_arms_have_no_gain() {
    let scored = fixture::score(&fixture::rows()).unwrap();
    assert_eq!(
        scored.partition(),
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Development
    );
    assert_eq!(scored.arms()[0].total.cases, 16);
    assert_eq!(scored.arms()[0].total.correct, 8);
    assert_eq!(scored.arms()[0].total.brier_sum_millionths, 4_000_000);
    assert_eq!(scored.arms()[1].total.correct, 16);
    assert_eq!(scored.arms()[2].families[0].cases, 8);
    assert_eq!(scored.arms()[2].families[1].correct, 8);
    let quality = scored.adapter_quality();
    assert!(quality.correct_non_regression);
    assert!(quality.brier_non_regression);
    assert!(!quality.aggregate_correct_gain);
    assert!(!quality.aggregate_brier_gain);
}

#[test]
fn malformed_row_counts_and_duplicate_order_reject() {
    for count in [0, 1, 15] {
        assert_eq!(
            fixture::score(&fixture::rows()[..count]),
            Err(neural_stream_memory_ir_core::materialization::evaluation::Error::RowCount)
        );
    }
    let mut input = fixture::rows();
    input.push(input[0]);
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::RowCount)
    );
    input = fixture::rows();
    input[1] = input[0];
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
    );
    input = fixture::rows();
    input.swap(0, 8);
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
    );
}

#[test]
fn unknown_or_wrong_partition_cannot_borrow_scores() {
    for partition in [
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Unknown,
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Selection,
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Final,
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::evaluation::score(
                partition,
                &fixture::rows()
            ),
            Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
        );
    }
    assert_eq!(
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Unknown.families(),
        None
    );
    for family in [0, 2, 4, 6, 5, 7, 8, 9, 255] {
        let mut input = fixture::rows();
        input[0].family = family;
        assert_eq!(
            fixture::score(&input),
            Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
        );
    }
    let mut input = fixture::rows();
    input[0].offset_count = neural_stream_memory_ir_contracts_core::ItemCount::from_items(0);
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
    );
    input = fixture::rows();
    input[0].positive_label = true;
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Cohort)
    );
}

#[test]
fn each_arm_rejects_outside_bounds_and_threshold_contradictions() {
    for arm in 0..3 {
        for (is_positive, error) in [
            (false, 250_001),
            (false, 1_000_001),
            (false, u32::MAX),
            (true, 249_999),
        ] {
            let mut input = fixture::rows();
            let invalid = neural_stream_memory_ir_core::materialization::evaluation::Measurement {
                positive: is_positive,
                brier_millionths: error,
            };
            if arm == 0 {
                input[0].no_memory = invalid;
            }
            if arm == 1 {
                input[0].explicit_memory = invalid;
            }
            if arm == 2 {
                input[0].adapter = invalid;
            }
            assert_eq!(
                fixture::score(&input),
                Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Measurement)
            );
        }
    }
}

// The Brier bound is inclusive: an adapter measurement of exactly the scale scores,
// and one millionth more is refused.
#[test]
fn brier_scale_is_accepted_but_one_above_is_rejected() {
    let mut input = fixture::rows();
    input[0].adapter = neural_stream_memory_ir_core::materialization::evaluation::Measurement {
        positive: true,
        brier_millionths: 1_000_000,
    };
    let scored = fixture::score(&input).expect("maximum bounded wrong-answer error");
    assert_eq!(scored.arms()[2].total.brier_sum_millionths, 1_000_000);

    input[0].adapter.brier_millionths = 1_000_001;
    assert_eq!(
        fixture::score(&input),
        Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Measurement)
    );
}

#[test]
fn quarter_error_can_cover_both_threshold_decisions() {
    let mut input = fixture::rows();
    for row in &mut input {
        row.adapter.brier_millionths = 250_000;
    }
    let scored = fixture::score(&input).unwrap();
    assert_eq!(scored.arms()[2].total.correct, 16);
    assert_eq!(scored.arms()[0].total.correct, 8);
    assert_eq!(
        scored.arms()[0].total.brier_sum_millionths,
        scored.arms()[2].total.brier_sum_millionths
    );
}

#[test]
fn aggregate_gain_cannot_hide_one_family_regression() {
    let mut input = fixture::rows();
    input[0].adapter = fixture::wrong(&input[0]);
    input[8].explicit_memory = fixture::wrong(&input[8]);
    input[9].explicit_memory = fixture::wrong(&input[9]);
    let scored = fixture::score(&input).unwrap();
    assert!(scored.arms()[2].total.correct > scored.arms()[1].total.correct);
    assert!(
        scored.arms()[2].total.brier_sum_millionths < scored.arms()[1].total.brier_sum_millionths
    );
    let quality = scored.adapter_quality();
    assert!(!quality.correct_non_regression);
    assert!(!quality.brier_non_regression);
    assert!(!quality.aggregate_correct_gain);
    assert!(!quality.aggregate_brier_gain);
}

#[test]
fn correctness_and_calibration_gains_stay_separate() {
    let mut input = fixture::rows();
    input[0].explicit_memory = fixture::wrong(&input[0]);
    let scored = fixture::score(&input).unwrap();
    assert!(scored.adapter_quality().aggregate_correct_gain);
    assert!(scored.adapter_quality().aggregate_brier_gain);
    input = fixture::rows();
    input[0].explicit_memory.brier_millionths = 100_000;
    let scored = fixture::score(&input).unwrap();
    assert!(!scored.adapter_quality().aggregate_correct_gain);
    assert!(scored.adapter_quality().aggregate_brier_gain);
}

#[test]
fn maximum_error_has_bounded_exact_totals() {
    let mut input = fixture::rows();
    for row in &mut input {
        row.adapter = fixture::wrong(row);
    }
    let scored = fixture::score(&input).unwrap();
    assert_eq!(scored.arms()[2].total.correct, 0);
    assert_eq!(scored.arms()[2].total.brier_sum_millionths, 16_000_000);
    assert_eq!(scored.arms()[2].families[0].brier_sum_millionths, 8_000_000);
    assert!(!scored.adapter_quality().correct_non_regression);
}

// Aggregate stability cannot hide a family-level base correctness drift.
#[test]
fn base_stability_rejects_a_correctness_shift_between_families() {
    let mut input = fixture::rows();
    // Preserve the immutable base's aggregate totals while moving one correct
    // answer from the first family to the second.
    input[0].no_memory.positive = false;
    input[12].no_memory.positive = false;
    let scored = fixture::score(&input).expect("measurements remain valid");
    assert_eq!(scored.arms()[0].total.cases, 16);
    assert_eq!(scored.arms()[0].total.correct, 8);
    assert_eq!(scored.arms()[0].total.brier_sum_millionths, 4_000_000);
    assert!(!neural_stream_memory_ir_core::materialization::evaluation::base_is_stable(&scored));
}

#[test]
fn invalid_probabilities_reject_before_measurement() {
    for value in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -0.000001,
        1.000001,
    ] {
        for label in [false, true] {
            assert_eq!(
                fixture::measure(value, label),
                Err(neural_stream_memory_ir_core::materialization::evaluation::Error::Probability)
            );
        }
    }
}

#[test]
fn rounding_preserves_unrounded_threshold_and_exact_boundaries() {
    let below = fixture::measure(0.4999999, false).unwrap();
    let above = fixture::measure(0.5000001, false).unwrap();
    assert!(!below.positive);
    assert!(above.positive);
    assert_eq!(below.brier_millionths, 250_000);
    assert_eq!(above.brier_millionths, 250_000);
    assert!(fixture::measure(0.5, false).unwrap().positive);
    assert_eq!(fixture::measure(0.0, false).unwrap().brier_millionths, 0);
    assert_eq!(
        fixture::measure(1.0, false).unwrap().brier_millionths,
        1_000_000
    );
    assert_eq!(fixture::measure(1.0, true).unwrap().brier_millionths, 0);
    assert_eq!(
        fixture::measure(0.125, false).unwrap().brier_millionths,
        15_625
    );
}
