//! Backup creation and isolated restore controls.

mod restoring;

/// A scheduled backup with no adapter completion stays planned.
pub(super) fn backup_planned() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-planned",
        fault: "adapter-completion-absent",
        config: super::adapter::Config {
            backup: super::sample::Backup::Unobserved,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::schedule(),
            ),
            super::sample::policy(),
            0xb1,
        )),
        expected: super::run::expect("planned:plan", 3),
    }
}

/// An adapter-observed complete copy is recorded as observed.
pub(super) fn backup_observed() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-observed",
        fault: "none",
        config: super::adapter::Config {
            backup: super::sample::Backup::Complete,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::schedule(),
            ),
            super::sample::policy(),
            0xb2,
        )),
        expected: super::run::expect("backup-observed:observe", 3)
            .durable()
            .observed(),
    }
}

/// A backup without an observed encryption-key identity is refused.
pub(super) fn backup_missing_key() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-missing-key",
        fault: "key-identity-unavailable",
        config: super::adapter::Config {
            backup: super::sample::Backup::Complete,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(None, super::sample::schedule()),
            super::sample::policy(),
            0xb3,
        )),
        expected: super::run::expect("refused:refuse", 2).refused("missing-key-identity"),
    }
}

/// An adapter-observed partial copy is refused rather than trusted.
pub(super) fn backup_partial() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-partial",
        fault: "partial-copy",
        config: super::adapter::Config {
            backup: super::sample::Backup::Partial,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::schedule(),
            ),
            super::sample::policy(),
            0xb4,
        )),
        expected: super::run::expect("refused:refuse", 3).refused("unverified-copy"),
    }
}

/// A schedule that already expired when the adapter observed the copy's
/// creation is refused.
pub(super) fn backup_retention_expired() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-retention-expired",
        fault: "retention-conflict",
        config: super::adapter::Config {
            backup: super::sample::Backup::Complete,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::expired_schedule(),
            ),
            super::sample::policy(),
            0xb5,
        )),
        expected: super::run::expect("refused:refuse", 3).refused("retention-expired"),
    }
}

/// An unmapped provider snapshot object never reaches the domain policy.
pub(super) fn backup_provider_snapshot() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-provider-snapshot-rejected",
        fault: "infrastructure-type",
        config: super::adapter::Config {
            backup: super::sample::Backup::ProviderSnapshot,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::schedule(),
            ),
            super::sample::policy(),
            0xb6,
        )),
        expected: super::run::expect("error:infrastructure-type", 2).unreceipted(),
    }
}

/// A failed backup adapter observes nothing and claims no copy.
pub(super) fn backup_adapter_failed() -> super::run::CaseInput {
    super::run::CaseInput {
        id: "backup-adapter-failed",
        fault: "adapter-failure",
        config: super::adapter::Config {
            backup: super::sample::Backup::Failed,
            ..super::adapter::Config::passed()
        },
        drive: super::run::Drive::Backup(super::sample::requests::backup_request(
            super::sample::requests::manifest(
                Some(super::sample::key()),
                super::sample::schedule(),
            ),
            super::sample::policy(),
            0xb7,
        )),
        expected: super::run::expect("error:port-adapter", 2).unreceipted(),
    }
}

/// Return every backup and restore control.
pub(super) fn cases() -> Result<Vec<super::run::CaseInput>, crate::recovery::Failure> {
    Ok(vec![
        backup_planned(),
        backup_observed(),
        backup_missing_key(),
        backup_partial(),
        backup_retention_expired(),
        backup_provider_snapshot(),
        backup_adapter_failed(),
        restoring::restore_published(),
        restoring::restore_missing_clock(),
        restoring::restore_graph_missing_edge(),
        restoring::restore_corruption_undetected(),
        restoring::restore_interrupted(),
        restoring::restore_missing_backup(),
        restoring::restore_stale_authority(),
        restoring::restore_not_isolated(),
        restoring::restore_publication_uncertain(),
    ])
}
