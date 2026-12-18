//! Observed campaign rows derived from admitted scores.

type Verdict = neural_stream_memory_ir_core::materialization::evaluation::Verdict;

/// Copy the admitted training facts onto a reported row.
pub(super) fn training_copy(loaded: &super::Loaded) -> super::super::TrainingRow {
    super::super::TrainingRow {
        steps: loaded.training.steps,
        samples: loaded.training.samples,
        rate: loaded.training.rate,
        initial_loss: loaded.training.initial_loss,
        last_pre_update_loss: loaded.training.last_pre_update_loss,
        maximum_gradient_error: loaded.training.maximum_gradient_error,
        parameters: loaded.training.parameters,
    }
}

/// Matched benefit comparison for one partition.
pub(super) fn benefit_row(label: &'static str, scored: &super::Scored) -> super::super::BenefitRow {
    let quality = scored.adapter_quality();
    let row = super::super::BenefitRow {
        partition: label,
        correct_non_regression: quality.correct_non_regression,
        brier_non_regression: quality.brier_non_regression,
        aggregate_correct_gain: quality.aggregate_correct_gain,
        aggregate_brier_gain: quality.aggregate_brier_gain,
    };
    debug_assert!(!row.aggregate_correct_gain || row.correct_non_regression);
    debug_assert!(!row.aggregate_brier_gain || row.brier_non_regression);
    row
}

/// Immutable-base observation for one partition.
pub(super) fn base_row(label: &'static str, scored: &super::Scored) -> super::super::BaseRow {
    let row = super::super::BaseRow {
        partition: label,
        cases: scored.arms()[0].total.cases,
        correct: scored.arms()[0].total.correct,
        brier_sum_millionths: scored.arms()[0].total.brier_sum_millionths,
        is_stable: neural_stream_memory_ir_core::materialization::evaluation::base_is_stable(
            scored,
        ),
    };
    assert!(row.is_stable);
    debug_assert_eq!(row.correct, 8);
    row
}

/// One measured arm row per arm, in frozen order.
pub fn arm_rows(label: &'static str, scored: &super::Scored) -> Vec<super::super::ArmRow> {
    let rows: Vec<super::super::ArmRow> = scored
        .arms()
        .iter()
        .zip(super::super::report::ARMS)
        .map(|(score, (_arm, arm_label))| super::super::ArmRow {
            partition: label,
            arm: arm_label,
            cases: score.total.cases,
            correct: score.total.correct,
            worst_family_correct: worst(score, |counts| counts.correct),
            brier_sum_millionths: score.total.brier_sum_millionths,
            worst_family_brier_millionths: worst(score, |counts| counts.brier_sum_millionths),
        })
        .collect();
    assert_eq!(rows.len(), super::super::report::ARMS.len());
    debug_assert!(
        rows.iter()
            .all(|row| row.cases == super::super::PARTITION_ROWS)
    );
    rows
}

/// Worst observed family value selected from one arm score.
fn worst(
    score: &neural_stream_memory_ir_core::materialization::evaluation::ArmScore,
    select: impl Fn(&neural_stream_memory_ir_core::materialization::evaluation::Counts) -> u32,
) -> u32 {
    score.families.iter().map(select).min().unwrap_or(0)
}

/// Admitted numerical facts of the frozen training run.
pub(super) fn training_row(
    decoded: &crate::materialization::scalar::Decoded,
    parameters: super::Parameters,
) -> super::super::TrainingRow {
    let row = super::super::TrainingRow {
        steps: decoded.summary().step_count,
        samples: decoded.trace().sample_count,
        rate: decoded.trace().learning_rate,
        initial_loss: decoded.summary().initial_loss,
        last_pre_update_loss: decoded.summary().last_pre_update_loss,
        maximum_gradient_error: decoded.summary().maximum_gradient_error,
        parameters,
    };
    assert_eq!(row.steps, 200);
    debug_assert_eq!(row.samples, 32);
    row
}

/// Observed byte count of one bounded product.
fn observed_bytes(value: usize) -> u64 {
    let Ok(observed) = u64::try_from(value) else {
        return 0;
    };
    debug_assert!(observed <= 1 << 20);
    observed
}

/// Explicit-memory comparisons performed by one full partition sweep.
fn lookup_comparisons(retained: usize) -> u64 {
    let rows = super::super::report::PARTITIONS.len();
    let Ok(total) = u64::try_from(rows.saturating_mul(retained).saturating_mul(16)) else {
        return u64::MAX;
    };
    assert_ne!(total, 0);
    total
}

/// The two complete products observed for this campaign.
pub(super) fn product_rows(loaded: &super::Loaded) -> Vec<super::super::ProductRow> {
    vec![
        super::super::ProductRow {
            role: "tensor",
            bytes: observed_bytes(loaded.tensor.len()),
            identity: digest(&loaded.tensor),
        },
        super::super::ProductRow {
            role: "transcript",
            bytes: observed_bytes(loaded.transcript.len()),
            identity: digest(&loaded.transcript),
        },
    ]
}

/// Observed cost of the frozen pilot, excluding non-reproducible measures.
pub(super) fn cost_row(
    host: &super::super::PilotHost,
    loaded: &super::Loaded,
) -> super::super::CostRow {
    super::super::CostRow {
        optimizer_steps: loaded.training.steps,
        samples_per_step: loaded.training.samples,
        tensor_bytes: observed_bytes(loaded.tensor.len()),
        transcript_bytes: observed_bytes(loaded.transcript.len()),
        explicit_lookup_comparisons: lookup_comparisons(loaded.corpus.len()),
        arm_evaluations: host.evaluations(),
        wall_time_included: false,
    }
}

/// Classify the frozen final-partition verdict.
pub(super) fn campaign_verdict(scored: &super::Scored) -> Verdict {
    neural_stream_memory_ir_core::materialization::evaluation::verdict(
        scored.adapter_quality(),
        neural_stream_memory_ir_core::materialization::evaluation::base_is_stable(scored),
    )
}

/// Observed dataset and cohort binding.
pub(super) fn dataset_row(
    observation: &crate::materialization::ports::DatasetObservation,
    corpus: &[super::Retained],
    cohorts: &super::Cohorts,
) -> super::super::DatasetRow {
    let row = super::super::DatasetRow {
        identity: hex(observation.identity),
        bytes: observation.bytes,
        training_rows: observed_bytes(corpus.len()),
        training_families: super::super::report::distinct(corpus.iter().map(|entry| entry.family)),
        partition_families: cohorts
            .iter()
            .map(|(_partition, rows)| {
                super::super::report::distinct(rows.iter().map(|entry| entry.family))
            })
            .collect(),
        held_out_families: super::super::report::held_out_families(cohorts),
    };
    assert_eq!(row.training_rows, 32);
    debug_assert_eq!(row.training_families.len(), 4);
    row
}

/// Frozen verdict label reported for one classified verdict.
pub(super) const fn verdict_label(value: Verdict) -> &'static str {
    if matches!(value, Verdict::AdapterBenefit) {
        "ADAPTER_BENEFIT"
    } else if matches!(value, Verdict::NoAdapterBenefit) {
        "NO_ADAPTER_BENEFIT"
    } else {
        "ADAPTER_REJECTED"
    }
}

/// Lowercase hex identity of one complete product.
fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Lowercase hex identity of one content identity.
fn hex(identity: super::Identity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
