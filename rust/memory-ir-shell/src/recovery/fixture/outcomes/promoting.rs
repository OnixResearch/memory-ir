//! Fenced-failover controls for the bounded campaign.
//!
//! Each control states the exact authority, replica, and fencing facts that
//! must stop or complete one role change. A healthy replica and a present
//! backup never authorize a transition on their own.

/// A fenced writer, admitted replica, and current authority fail over.
pub(super) fn failover_transitions() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-transitions",
        fault: "none",
        config: super::super::adapter::Config {
            replica: super::super::sample::Replica::Fresh,
            fencing: super::super::sample::Fencing::Fenced,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd1,
            ),
        ),
        expected: super::super::run::expect("failed-over:transition", 5)
            .transitioned()
            .observed(),
    }
}

/// Repeating one identical failover replays and repeats no effect.
pub(super) fn failover_duplicate() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-duplicate",
        fault: "duplicate-failover",
        config: super::super::adapter::Config {
            replica: super::super::sample::Replica::Fresh,
            fencing: super::super::sample::Fencing::Fenced,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::RepeatedFailover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd2,
            ),
        ),
        expected: super::super::run::expect("failed-over:transition", 6)
            .transitioned()
            .observed()
            .replayed(),
    }
}

/// A prior writer still accepting writes stops the role change.
pub(super) fn failover_fencing_failed() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-fencing-failed",
        fault: "failed-fencing",
        config: super::super::adapter::Config {
            fencing: super::super::sample::Fencing::StillWriting,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd3,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4).refused("fencing-failed"),
    }
}

/// An unobserved fencing result stops the role change.
pub(super) fn failover_fencing_unobserved() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-fencing-unobserved",
        fault: "fencing-unobserved",
        config: super::super::adapter::Config {
            fencing: super::super::sample::Fencing::Unobserved,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd4,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4).refused("fencing-unknown"),
    }
}

/// Expired authority stops the role change even with observed fencing.
pub(super) fn failover_stale_authority() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-stale-authority",
        fault: "stale-authority",
        config: super::super::adapter::Config {
            fencing: super::super::sample::Fencing::Fenced,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::expired_authority()),
                0xd5,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4).refused("authority-stale"),
    }
}

/// A replica that is not at the active epoch is not admitted.
pub(super) fn failover_replica_stale() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-replica-stale",
        fault: "stale-replica",
        config: super::super::adapter::Config {
            replica: super::super::sample::Replica::BehindEpoch,
            fencing: super::super::sample::Fencing::Fenced,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd6,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4)
            .refused("replica-not-admitted"),
    }
}

/// A complete observed backup does not authorize a role change.
pub(super) fn failover_backup_presence() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-backup-presence-refused",
        fault: "backup-present-fencing-unknown",
        config: super::super::adapter::Config {
            backup: super::super::sample::Backup::Complete,
            fencing: super::super::sample::Fencing::Unobserved,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd7,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4).refused("fencing-unknown"),
    }
}

/// A healthy replica does not authorize a role change on its own.
pub(super) fn failover_replica_health() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-replica-health-refused",
        fault: "replica-health-fencing-unknown",
        config: super::super::adapter::Config {
            replica: super::super::sample::Replica::Fresh,
            fencing: super::super::sample::Fencing::Unobserved,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd8,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 4).refused("fencing-unknown"),
    }
}

/// A transition observed for a different writer stops the role change.
pub(super) fn failover_transition_mismatched() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-transition-mismatched",
        fault: "transition-observation-mismatch",
        config: super::super::adapter::Config {
            transition: super::super::sample::Transition::Mismatched,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xd9,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 5)
            .transitioned()
            .refused("transition-unobserved"),
    }
}

/// A failed transition adapter leaves no new active writer.
pub(super) fn failover_transition_failed() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "failover-transition-failed",
        fault: "transition-failure",
        config: super::super::adapter::Config {
            transition: super::super::sample::Transition::Failed,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Failover(
            super::super::sample::requests::failover_request(
                Some(super::super::sample::authority_transition()),
                0xda,
            ),
        ),
        expected: super::super::run::expect("failover-stopped:stop", 5)
            .transitioned()
            .refused("transition-unobserved"),
    }
}
