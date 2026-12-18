//! Deterministic campaign gates over the observed host, corpus, and scores.

/// Complete product roles the campaign must serve, in frozen order.
const PRODUCT_ROLES: [crate::materialization::ports::ProductRole; 2] = [
    crate::materialization::ports::ProductRole::Tensor,
    crate::materialization::ports::ProductRole::Transcript,
];

/// Arm rows expected for every admitted partition.
pub(super) const fn expected_arm_rows() -> usize {
    super::super::report::PARTITIONS
        .len()
        .saturating_mul(super::super::report::ARMS.len())
}

/// Whether the injected dataset port was called exactly once.
const fn is_single_dataset_read(host: &super::super::PilotHost) -> bool {
    host.dataset_reads() == 1
}

/// Whether every complete product role was served in frozen order.
fn served_both_products(host: &super::super::PilotHost) -> bool {
    host.serves().eq(&PRODUCT_ROLES)
}

/// Whether the admitted training facts match the frozen referee protocol.
const fn is_referee_gated(training: &super::super::TrainingRow) -> bool {
    training.steps == 200
        && training.samples == 32
        && training.rate == 0.4
        && training.maximum_gradient_error < 1e-6
}

/// Whether every arm was measured on every admitted partition.
fn has_all_arm_rows(measured: &super::Measured) -> bool {
    measured.arms.len().eq(&expected_arm_rows())
}

/// Whether the final partition was measured completely.
fn is_final_partition_complete(measured: &super::Measured) -> bool {
    measured.final_scored.arms()[2]
        .total
        .cases
        .eq(&super::super::PARTITION_ROWS)
}

/// Named campaign gates over one observed host, corpus, and score set.
pub(super) fn verdict_rows(
    host: &super::super::PilotHost,
    loaded: &super::Loaded,
    measured: &super::Measured,
) -> [(&'static str, bool); 5] {
    [
        ("dataset-port-called-once", is_single_dataset_read(host)),
        ("complete-product-roles-served", served_both_products(host)),
        (
            "training-is-referee-gated",
            is_referee_gated(&loaded.training),
        ),
        (
            "arms-measured-on-every-partition",
            has_all_arm_rows(measured),
        ),
        (
            "final-partition-measured-completely",
            is_final_partition_complete(measured),
        ),
    ]
}
