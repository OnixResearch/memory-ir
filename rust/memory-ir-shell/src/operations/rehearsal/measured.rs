//! Service indicators measured over controlled fixture clocks and drill
//! observations, judged by the core against explicit thresholds.

/// One interval on the controlled fixture clock.
#[derive(Clone, Copy)]
struct Window {
    started_at_ms: u64,
    finished_at_ms: u64,
}

/// Fixture probe windows on the controlled clock.
const PROBE_WINDOWS: [Window; 4] = [
    Window {
        started_at_ms: 100_000,
        finished_at_ms: 100_042,
    },
    Window {
        started_at_ms: 100_100,
        finished_at_ms: 100_131,
    },
    Window {
        started_at_ms: 100_200,
        finished_at_ms: 100_257,
    },
    Window {
        started_at_ms: 100_300,
        finished_at_ms: 100_318,
    },
];
/// Enqueue instant of the oldest queued intake item on the controlled clock.
const OLDEST_ENQUEUED_AT_MS: u64 = 98_800;
/// Instant the replica last applied the writer's epoch on the controlled clock.
const REPLICA_APPLIED_AT_MS: u64 = 99_700;
/// Instant the newest verified backup was created on the controlled clock.
const BACKUP_CREATED_AT_MS: u64 = 94_000;
/// Parts per million in one.
const WHOLE_PPM: u64 = 1_000_000;
/// Milliseconds per second.
const SECOND_MS: u64 = 1_000;

/// Drill observations the indicators are measured from.
pub(super) struct Inputs {
    pub(super) joined_count: u32,
    pub(super) service_count: u32,
    pub(super) revocation_age_ms: u64,
    pub(super) recovery_time_seconds: Option<i64>,
    pub(super) failed_step_count: u32,
}

/// Measured values.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct SampleRow {
    /// Admitted-join probes in parts per million.
    pub availability_ppm: u32,
    /// Worst probe latency.
    pub latency_ms: u64,
    /// Oldest queued item age.
    pub queue_age_ms: u64,
    /// Replica lag.
    pub repository_lag_ms: u64,
    /// Newest verified backup age.
    pub backup_age_ms: u64,
    /// Revocation-observation age at signing admission.
    pub revocation_age_ms: u64,
    /// Failed positive steps.
    pub error_count: u64,
    /// Observed restore duration from the recovery receipt.
    pub recovery_ms: u64,
}

/// Explicit thresholds.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ThresholdRow {
    /// Minimum availability.
    pub min_availability_ppm: u32,
    /// Maximum latency.
    pub max_latency_ms: u64,
    /// Maximum queue age.
    pub max_queue_age_ms: u64,
    /// Maximum repository lag.
    pub max_repository_lag_ms: u64,
    /// Maximum backup age.
    pub max_backup_age_ms: u64,
    /// Maximum revocation age.
    pub max_revocation_age_ms: u64,
    /// Maximum error count.
    pub max_error_count: u64,
    /// Maximum restore duration.
    pub max_recovery_ms: u64,
}

/// Measured indicators and their threshold judgement.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct IndicatorRow {
    /// Measurement source disclosure.
    pub source: &'static str,
    /// Measured values.
    pub measured: SampleRow,
    /// Explicit thresholds.
    pub thresholds: ThresholdRow,
    /// Indicators outside their thresholds.
    pub breaches: Vec<String>,
    /// Always false: measurements establish no service-level objective.
    pub is_slo_claimed: bool,
}

fn elapsed_ms(window: Window) -> Result<u64, super::super::Error> {
    window
        .finished_at_ms
        .checked_sub(window.started_at_ms)
        .ok_or(super::super::Error::Fixture("clock ran backward"))
}

fn availability_ppm(inputs: &Inputs) -> Result<u32, super::super::Error> {
    let scaled = u64::from(inputs.joined_count)
        .checked_mul(WHOLE_PPM)
        .ok_or(super::super::Error::Fixture("availability overflow"))?;
    let ratio = scaled
        .checked_div(u64::from(inputs.service_count))
        .ok_or(super::super::Error::Fixture("no services probed"))?;
    u32::try_from(ratio).map_err(|_error| super::super::Error::Fixture("availability range"))
}

fn recovery_ms(inputs: &Inputs) -> Result<u64, super::super::Error> {
    let seconds = inputs
        .recovery_time_seconds
        .ok_or(super::super::Error::Fixture("restore duration unobserved"))?;
    let seconds = u64::try_from(seconds)
        .map_err(|_error| super::super::Error::Fixture("negative restore duration"))?;
    seconds
        .checked_mul(SECOND_MS)
        .ok_or(super::super::Error::Fixture("restore duration overflow"))
}

/// Window from one recorded instant to the fixture clock's current instant.
const fn until_now(started_at_ms: u64) -> Window {
    Window {
        started_at_ms,
        finished_at_ms: super::sample::NOW_MS,
    }
}

// r[impl memory_operations.receipt]
/// Measure every indicator and judge it against the explicit thresholds.
///
/// # Errors
///
/// Returns a fixture failure when a measurement is absent or out of range.
pub(super) fn assess(inputs: &Inputs) -> Result<IndicatorRow, super::super::Error> {
    let mut latency_ms = 0_u64;
    for window in PROBE_WINDOWS {
        latency_ms = latency_ms.max(elapsed_ms(window)?);
    }
    let sample = neural_stream_memory_ir_core::operations::Sample {
        availability_ppm: availability_ppm(inputs)?,
        latency_ms,
        queue_age_ms: elapsed_ms(until_now(OLDEST_ENQUEUED_AT_MS))?,
        repository_lag_ms: elapsed_ms(until_now(REPLICA_APPLIED_AT_MS))?,
        backup_age_ms: elapsed_ms(until_now(BACKUP_CREATED_AT_MS))?,
        revocation_age_ms: inputs.revocation_age_ms,
        error_count: u64::from(inputs.failed_step_count),
        recovery_ms: recovery_ms(inputs)?,
    };
    let limits = super::sample::reviewed::THRESHOLDS;
    let breaches = neural_stream_memory_ir_core::operations::breaches(&sample, &limits);
    debug_assert!(latency_ms > 0);
    debug_assert!(breaches.len() <= 8);
    Ok(IndicatorRow {
        source: "controlled fixture clocks and drill observations",
        measured: SampleRow {
            availability_ppm: sample.availability_ppm,
            latency_ms: sample.latency_ms,
            queue_age_ms: sample.queue_age_ms,
            repository_lag_ms: sample.repository_lag_ms,
            backup_age_ms: sample.backup_age_ms,
            revocation_age_ms: sample.revocation_age_ms,
            error_count: sample.error_count,
            recovery_ms: sample.recovery_ms,
        },
        thresholds: ThresholdRow {
            min_availability_ppm: limits.min_availability_ppm,
            max_latency_ms: limits.max_latency_ms,
            max_queue_age_ms: limits.max_queue_age_ms,
            max_repository_lag_ms: limits.max_repository_lag_ms,
            max_backup_age_ms: limits.max_backup_age_ms,
            max_revocation_age_ms: limits.max_revocation_age_ms,
            max_error_count: limits.max_error_count,
            max_recovery_ms: limits.max_recovery_ms,
        },
        breaches: breaches.iter().map(super::super::label).collect(),
        is_slo_claimed: false,
    })
}
