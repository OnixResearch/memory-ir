//! Replica, fenced-failover, and retention-propagation controls.

mod erasure;
mod promoting;

/// A fresh read-only replica serves reads at its bound epoch.
pub(super) fn replica_serves_read() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-fresh-serves-read",
        fault: "none",
        config: super::adapter::Config {
            replica: super::sample::Replica::Fresh,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc1,
        )),
        expected: super::run::expect("replica-served:serve", 3).observed(),
    }
}

/// A lag exactly at the reviewed bound still serves reads.
pub(super) fn replica_at_bound() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-at-bound-serves-read",
        fault: "none",
        config: super::adapter::Config {
            replica: super::sample::Replica::AtBound,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc2,
        )),
        expected: super::run::expect("replica-served:serve", 3).observed(),
    }
}

/// A fresh replica at the active epoch still cannot write.
pub(super) fn replica_write_denied() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-fresh-write-denied",
        fault: "replica-write-attempt",
        config: super::adapter::Config {
            replica: super::sample::Replica::Fresh,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Transaction,
            0xc3,
        )),
        expected: super::run::expect("replica-write-denied:deny-write", 3)
            .refused("replica-write-not-authorized"),
    }
}

/// A replica behind the admitted lag bound is stale.
pub(super) fn replica_stale_lag() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-stale-lag",
        fault: "stale-replica",
        config: super::adapter::Config {
            replica: super::sample::Replica::StaleLag,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc4,
        )),
        expected: super::run::expect("replica-stale:deny-stale", 3).refused("lag-exceeds-policy"),
    }
}

/// A replica within the admitted lag but bound to another epoch than the
/// active one is stale.
pub(super) fn replica_behind_epoch() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-behind-epoch",
        fault: "stale-replica",
        config: super::adapter::Config {
            replica: super::sample::Replica::BehindEpoch,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc7,
        )),
        expected: super::run::expect("replica-stale:deny-stale", 3).refused("not-at-active-epoch"),
    }
}

/// A replica with no lag observation is stale rather than fresh.
pub(super) fn replica_missing_lag() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-missing-lag",
        fault: "lag-unobserved",
        config: super::adapter::Config {
            replica: super::sample::Replica::MissingLag,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc5,
        )),
        expected: super::run::expect("replica-stale:deny-stale", 3)
            .refused("missing-lag-observation"),
    }
}

/// A replica that no longer observes itself read-only is stale.
pub(super) fn replica_not_read_only() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "replica-not-read-only",
        fault: "read-only-role-lost",
        config: super::adapter::Config {
            replica: super::sample::Replica::Writable,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Replica(super::sample::requests::replica_request(
            neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
            0xc6,
        )),
        expected: super::run::expect("replica-stale:deny-stale", 3).refused("not-read-only"),
    }
}

/// Return every replica, failover, and propagation control.
pub(super) fn cases() -> Result<Vec<super::run::CaseInput>, crate::recovery::Failure> {
    Ok(vec![
        replica_serves_read(),
        replica_at_bound(),
        replica_write_denied(),
        replica_stale_lag(),
        replica_behind_epoch(),
        replica_missing_lag(),
        replica_not_read_only(),
        promoting::failover_transitions(),
        promoting::failover_duplicate(),
        promoting::failover_fencing_failed(),
        promoting::failover_fencing_unobserved(),
        promoting::failover_stale_authority(),
        promoting::failover_replica_stale(),
        promoting::failover_backup_presence(),
        promoting::failover_replica_health(),
        promoting::failover_transition_mismatched(),
        promoting::failover_transition_failed(),
        erasure::propagation_complete(),
        erasure::propagation_backup_retains(),
        erasure::propagation_unknown_outcome(),
        erasure::propagation_hold_withholds(),
        erasure::propagation_missing_clock(),
        erasure::propagation_withdraw(),
    ])
}
