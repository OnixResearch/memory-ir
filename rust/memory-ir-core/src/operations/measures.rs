//! Measured service indicators judged against explicit thresholds.
//!
//! A threshold judgement reports what was measured. It never establishes a
//! service-level guarantee.

/// One measured service indicator.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Indicator {
    /// Fraction of successful probes.
    Availability,
    /// Worst observed request latency.
    Latency,
    /// Oldest queued item age.
    QueueAge,
    /// Replica lag behind the writer.
    RepositoryLag,
    /// Age of the newest verified backup.
    BackupAge,
    /// Age of the newest revocation observation.
    RevocationAge,
    /// Counted errors.
    Errors,
    /// Observed restore duration.
    Recovery,
}

/// Measured indicator values for one bounded window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sample {
    /// Successful probes in parts per million.
    pub availability_ppm: u32,
    /// Worst observed request latency.
    pub latency_ms: u64,
    /// Oldest queued item age.
    pub queue_age_ms: u64,
    /// Replica lag behind the writer.
    pub repository_lag_ms: u64,
    /// Age of the newest verified backup.
    pub backup_age_ms: u64,
    /// Age of the newest revocation observation.
    pub revocation_age_ms: u64,
    /// Counted errors.
    pub error_count: u64,
    /// Observed restore duration.
    pub recovery_ms: u64,
}

/// Explicit reviewed thresholds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Thresholds {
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

// r[impl memory_operations.receipt]
/// Return every indicator outside its threshold, in declaration order.
#[must_use]
pub fn breaches(sample: &Sample, thresholds: &Thresholds) -> alloc::vec::Vec<Indicator> {
    let checks = [
        (
            Indicator::Availability,
            sample.availability_ppm < thresholds.min_availability_ppm,
        ),
        (
            Indicator::Latency,
            sample.latency_ms > thresholds.max_latency_ms,
        ),
        (
            Indicator::QueueAge,
            sample.queue_age_ms > thresholds.max_queue_age_ms,
        ),
        (
            Indicator::RepositoryLag,
            sample.repository_lag_ms > thresholds.max_repository_lag_ms,
        ),
        (
            Indicator::BackupAge,
            sample.backup_age_ms > thresholds.max_backup_age_ms,
        ),
        (
            Indicator::RevocationAge,
            sample.revocation_age_ms > thresholds.max_revocation_age_ms,
        ),
        (
            Indicator::Errors,
            sample.error_count > thresholds.max_error_count,
        ),
        (
            Indicator::Recovery,
            sample.recovery_ms > thresholds.max_recovery_ms,
        ),
    ];
    debug_assert_eq!(checks.len(), 8);
    let mut breached = alloc::vec::Vec::with_capacity(checks.len());
    for (indicator, is_breached) in checks {
        if is_breached {
            breached.push(indicator);
        }
    }
    debug_assert!(breached.len() <= checks.len());
    breached
}
