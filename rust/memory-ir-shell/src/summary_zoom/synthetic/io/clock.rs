//! Linux physical clock adapter for observed synthetic shell effects.
//! Each read invokes the host clock again; domain valid/record time remains
//! explicit and separate from these effect timestamps.

/// Monotonic physical timestamp. Its arbitrary kernel epoch is never a valid
/// or recorded domain time and must never be serialized as wall-clock time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MonotonicStamp(std::time::Duration);

impl MonotonicStamp {
    pub(crate) fn checked_add(self, duration: std::time::Duration) -> Option<Self> {
        self.0.checked_add(duration).map(Self)
    }

    pub(crate) fn checked_duration_since(
        self,
        earlier: Self,
    ) -> Result<std::time::Duration, String> {
        self.0
            .checked_sub(earlier.0)
            .ok_or_else(|| "physical monotonic clock reversed".to_string())
    }

    pub(crate) fn saturating_duration_since(self, earlier: Self) -> std::time::Duration {
        self.0.saturating_sub(earlier.0)
    }
}

fn physical_time(clock: rustix::time::ClockId) -> Result<std::time::Duration, String> {
    let sampled = rustix::time::clock_gettime_dynamic(rustix::time::DynamicClockId::Known(clock))
        .map_err(|error| error.to_string())?;
    let seconds = u64::try_from(sampled.tv_sec).map_err(|_| "physical time before epoch")?;
    let nanoseconds =
        u32::try_from(sampled.tv_nsec).map_err(|_| "negative physical nanoseconds")?;
    if nanoseconds >= 1_000_000_000 {
        return Err("invalid physical nanoseconds".to_string());
    }
    Ok(std::time::Duration::new(seconds, nanoseconds))
}

/// Fresh physical realtime observation for observed effects and audit entries.
pub fn wall_unix_ns() -> Result<u128, String> {
    let sampled = physical_time(rustix::time::ClockId::Realtime)?;
    u128::from(sampled.as_secs())
        .checked_mul(1_000_000_000)
        .and_then(|seconds_ns| seconds_ns.checked_add(u128::from(sampled.subsec_nanos())))
        .ok_or_else(|| "physical wall clock overflow".to_string())
}

/// Fresh monotonic read before a bounded physical operation.
pub(crate) fn monotonic_now() -> Result<MonotonicStamp, String> {
    physical_time(rustix::time::ClockId::Monotonic).map(MonotonicStamp)
}

/// Fresh physical BOOTTIME for arm progress observed by the external watchdog.
/// Unlike MONOTONIC, this clock includes time while the host is suspended.
pub(crate) fn boottime_now_ns() -> Result<u128, String> {
    physical_time(rustix::time::ClockId::Boottime).map(|stamp| stamp.as_nanos())
}

/// Fresh monotonic read after the operation; a reversed clock fails closed.
pub(crate) fn elapsed_since(start: MonotonicStamp) -> Result<std::time::Duration, String> {
    monotonic_now()?.checked_duration_since(start)
}
