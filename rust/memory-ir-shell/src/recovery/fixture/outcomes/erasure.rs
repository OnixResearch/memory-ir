//! Retention-propagation controls for the bounded campaign.
//!
//! Each control states the exact copy outcomes that must complete, withhold,
//! or refuse one propagation. An unobserved copy outcome never becomes a
//! complete-erasure claim.

/// Every in-scope copy reports the requested observed outcome.
pub(super) fn propagation_complete() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-complete",
        fault: "none",
        config: super::super::adapter::Config::passed()
            .with_copy(
                super::super::sample::copy(
                    0xe1,
                    neural_stream_memory_ir_core::recovery::CopyRole::Backup,
                ),
                super::super::sample::CopyBehaviour::Honours,
            )
            .with_copy(
                super::super::sample::copy(
                    0xe2,
                    neural_stream_memory_ir_core::recovery::CopyRole::Replica,
                ),
                super::super::sample::CopyBehaviour::Honours,
            ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Purge,
                None,
                Some(super::super::sample::now()),
                0xe0,
            ),
        ),
        expected: super::super::run::expect("copies-complete:complete", 5).observed(),
    }
}

/// A backup that still retains the payload keeps deletion incomplete.
pub(super) fn propagation_backup_retains() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-backup-retains",
        fault: "retention-conflict",
        config: super::super::adapter::Config::passed()
            .with_copy(
                super::super::sample::copy(
                    0xe3,
                    neural_stream_memory_ir_core::recovery::CopyRole::Backup,
                ),
                super::super::sample::CopyBehaviour::Retains,
            )
            .with_copy(
                super::super::sample::copy(
                    0xe4,
                    neural_stream_memory_ir_core::recovery::CopyRole::Replica,
                ),
                super::super::sample::CopyBehaviour::Honours,
            ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Purge,
                None,
                Some(super::super::sample::now()),
                0xe5,
            ),
        ),
        expected: super::super::run::expect("copies-incomplete:incomplete", 5).pending(1),
    }
}

/// An uncertain copy outcome blocks a complete-deletion claim.
pub(super) fn propagation_unknown_outcome() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-unknown-outcome",
        fault: "copy-outcome-unknown",
        config: super::super::adapter::Config::passed().with_copy(
            super::super::sample::copy(
                0xe6,
                neural_stream_memory_ir_core::recovery::CopyRole::Backup,
            ),
            super::super::sample::CopyBehaviour::Uncertain,
        ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Purge,
                None,
                Some(super::super::sample::now()),
                0xe7,
            ),
        ),
        expected: super::super::run::expect("copies-incomplete:incomplete", 4).pending(1),
    }
}

/// An active hold withholds every copy without a destructive effect.
pub(super) fn propagation_hold_withholds() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-hold-withholds",
        fault: "retention-conflict",
        config: super::super::adapter::Config::passed().with_copy(
            super::super::sample::copy(
                0xe8,
                neural_stream_memory_ir_core::recovery::CopyRole::Backup,
            ),
            super::super::sample::CopyBehaviour::Honours,
        ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Purge,
                Some(super::super::sample::hold()),
                Some(super::super::sample::now()),
                0xe9,
            ),
        ),
        expected: super::super::run::expect("copies-withheld:withhold", 3)
            .pending(1)
            .refused("hold-retains-copies"),
    }
}

/// Propagation without an observed clock is refused.
pub(super) fn propagation_missing_clock() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-missing-clock",
        fault: "clock-observation-absent",
        config: super::super::adapter::Config::passed().with_copy(
            super::super::sample::copy(
                0xea,
                neural_stream_memory_ir_core::recovery::CopyRole::Replica,
            ),
            super::super::sample::CopyBehaviour::Honours,
        ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Purge,
                None,
                None,
                0xeb,
            ),
        ),
        expected: super::super::run::expect("refused:refuse", 3).refused("missing-clock"),
    }
}

/// A withdrawal propagates to every in-scope copy.
pub(super) fn propagation_withdraw() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "propagation-withdraw",
        fault: "none",
        config: super::super::adapter::Config::passed().with_copy(
            super::super::sample::copy(
                0xec,
                neural_stream_memory_ir_core::recovery::CopyRole::Replica,
            ),
            super::super::sample::CopyBehaviour::Honours,
        ),
        drive: super::super::run::Drive::Propagation(
            super::super::sample::requests::propagation_request(
                neural_stream_memory_ir_core::recovery::CopyOperation::Withdraw,
                None,
                Some(super::super::sample::now()),
                0xed,
            ),
        ),
        expected: super::super::run::expect("copies-complete:complete", 4).observed(),
    }
}
