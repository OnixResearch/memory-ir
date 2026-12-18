//! Matched-arm measurement over admitted partitions.

type Partition = neural_stream_memory_ir_core::materialization::evaluation::Partition;
type Scored = neural_stream_memory_ir_core::materialization::evaluation::Scored;
type Row = neural_stream_memory_ir_core::materialization::evaluation::Row;
type Measurement = neural_stream_memory_ir_core::materialization::evaluation::Measurement;
type CohortRow = neural_stream_memory_ir_core::materialization::evaluation::CohortRow;
type Retained = neural_stream_memory_ir_core::materialization::evaluation::Retained;
type Cohorts = super::inputs::Cohorts;

use super::super::ports::EvaluatorPort;

/// Partition labels in frozen order.
pub const PARTITIONS: [(&str, Partition); 3] = [
    ("development", Partition::Development),
    ("selection", Partition::Selection),
    ("final", Partition::Final),
];
/// Arm labels in frozen order.
pub const ARMS: [(super::super::ports::ArmKind, &str); 3] = [
    (super::super::ports::ArmKind::NoMemory, "no-memory"),
    (
        super::super::ports::ArmKind::ExplicitMemory,
        "explicit-memory",
    ),
    (super::super::ports::ArmKind::Adapter, "adapter"),
];

/// Resolve one partition's ordered cohort, refusing a list without it.
pub fn cohort_rows(
    cohorts: &Cohorts,
    partition: Partition,
) -> Result<Vec<CohortRow>, super::Failure> {
    let found = cohorts
        .iter()
        .find(|(entry, _rows)| *entry == partition)
        .map(|(_entry, rows)| rows.clone());
    found.ok_or(super::Failure::Dataset)
}

/// Admit every observed cohort against the frozen partition shapes, in the
/// frozen development, selection, final order. Any other order is refused.
pub fn admitted_cohorts(
    observed: &[super::super::ports::CohortObservation],
) -> Result<Cohorts, super::Failure> {
    if observed.len() != PARTITIONS.len() {
        return Err(super::Failure::Dataset);
    }
    let cohorts = observed
        .iter()
        .zip(PARTITIONS)
        .map(|(cohort, (_label, partition))| {
            if cohort.partition != partition {
                return Err(super::Failure::Dataset);
            }
            let admitted = neural_stream_memory_ir_core::materialization::evaluation::admit_cohort(
                cohort.partition,
                &cohort.rows,
            )
            .map_err(|_error| super::Failure::Dataset)?;
            Ok((cohort.partition, admitted.rows().to_vec()))
        })
        .collect::<Result<Cohorts, super::Failure>>()?;
    assert_eq!(cohorts.len(), PARTITIONS.len());
    debug_assert!(!cohorts.is_empty());
    Ok(cohorts)
}

/// Evaluate all three arms over one admitted partition.
pub fn measure_partition(
    host: &mut super::PilotHost,
    partition: Partition,
    rows: &[CohortRow],
    corpus: &[Retained],
    parameters: super::super::ports::TensorParameters,
) -> Result<Scored, super::Failure> {
    let mut measured = Vec::with_capacity(rows.len());
    for row in rows {
        let mut values = [Measurement {
            positive: false,
            brier_millionths: 0,
        }; 3];
        for (index, (arm, _label)) in ARMS.iter().enumerate() {
            let probability = host
                .probability(super::super::ports::EvaluationRequest {
                    partition,
                    family: row.family,
                    step_index: row.offset.items(),
                    scalar: row.scalar,
                    positive_label: row.positive_label,
                    arm: *arm,
                    parameters,
                    training: corpus,
                })
                .map_err(|_error| super::Failure::Control)?;
            values[index] = neural_stream_memory_ir_core::materialization::evaluation::measure(
                probability,
                row.positive_label,
            )
            .map_err(|_error| super::Failure::Control)?;
        }
        measured.push(Row {
            family: row.family,
            offset_count: row.offset,
            positive_label: row.positive_label,
            no_memory: values[0],
            explicit_memory: values[1],
            adapter: values[2],
        });
    }
    assert_eq!(measured.len(), rows.len());
    neural_stream_memory_ir_core::materialization::evaluation::score(partition, &measured)
        .map_err(|_error| super::Failure::Control)
}

/// Distinct family identities in ascending order.
pub fn distinct(values: impl Iterator<Item = u8>) -> Vec<u8> {
    let mut collected: Vec<u8> = values.collect();
    collected.sort_unstable();
    collected.dedup();
    collected
}

/// Every held-out family identity across all cohorts.
pub fn held_out_families(cohorts: &Cohorts) -> Vec<u8> {
    distinct(
        cohorts
            .iter()
            .flat_map(|(_partition, rows)| rows.iter().map(|row| row.family)),
    )
}

mod admission;

pub use admission::routing_controls;
