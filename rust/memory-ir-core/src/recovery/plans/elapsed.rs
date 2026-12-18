//! Bounded recovery-point and recovery-time measurements.
//!
//! Every measurement derives from supplied epoch positions and clock
//! observations. A measurement is a drill result, never a service guarantee.

/// One observed epoch position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpochPosition {
    /// Epoch identity at this position.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Monotone sequence number of this epoch.
    pub sequence: u64,
}

/// Observed recovery-point gap between two epoch positions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PointObservation {
    /// Position the repository had reached before the fault.
    pub lost_from: EpochPosition,
    /// Position restored from the backup or promoted replica.
    pub restored_to: EpochPosition,
}

/// One observed wall-clock window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClockWindow {
    /// Instant at which the drill started.
    pub started_at: i64,
    /// Instant at which the drill observed the restored state.
    pub finished_at: i64,
}

/// Explicit measurements supplied for one restore admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RestoreObservation {
    /// Observed recovery-point gap.
    pub point: PointObservation,
    /// Observed wall-clock window, when one exists.
    pub clock: Option<ClockWindow>,
}

/// Bounded measurements derived from explicit observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Metrics {
    /// Restored epoch.
    pub restored_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Transactions between the lost and restored epoch positions.
    pub recovery_point_transactions: u64,
    /// Observed recovery time, absent when no clock window was supplied.
    pub recovery_time_seconds: Option<i64>,
}

/// Measure the bounded recovery point and recovery time.
///
/// The recovery point derives from two explicit epoch positions. The recovery
/// time derives from one explicit clock window and is absent when none was
/// observed, so no metric is invented from a clock this core never reads. A
/// window that ends before it starts is rejected, never measured as negative.
pub fn measure(
    point: PointObservation,
    window: Option<ClockWindow>,
) -> Result<Metrics, crate::recovery::Error> {
    let distance = point
        .lost_from
        .sequence
        .checked_sub(point.restored_to.sequence)
        .ok_or(crate::recovery::Error::InvalidPointObservation)?;
    let recovery_time_seconds = match window {
        None => None,
        Some(observed) => {
            // A window that ends before it starts observed no elapsed time.
            if observed.finished_at < observed.started_at {
                return Err(crate::recovery::Error::InvalidClockWindow);
            }
            Some(
                observed
                    .finished_at
                    .checked_sub(observed.started_at)
                    .ok_or(crate::recovery::Error::InvalidClockWindow)?,
            )
        }
    };
    debug_assert!(distance <= point.lost_from.sequence);
    debug_assert!(recovery_time_seconds.is_none_or(|value| value >= 0));
    Ok(Metrics {
        restored_epoch: point.restored_to.epoch,
        recovery_point_transactions: distance,
        recovery_time_seconds,
    })
}
