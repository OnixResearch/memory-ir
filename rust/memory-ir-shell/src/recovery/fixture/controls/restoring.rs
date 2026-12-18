//! Isolated-restore controls for the bounded campaign.
//!
//! Every control states the exact adapter facts that must lead to the
//! expected receipt. A staged copy is never reported as published, and a
//! refused restore never reports an epoch.

/// A fully verified restore publishes the restored epoch.
pub(super) fn restore_published() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-published",
        fault: "none",
        config: super::super::adapter::Config::passed(),
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("restore-published:publish", 4)
            .published()
            .timed()
            .observed(),
    }
}

/// A restore without a clock window emits no recovery-time metric.
pub(super) fn restore_missing_clock() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-missing-clock",
        fault: "clock-observation-absent",
        config: super::super::adapter::Config::passed(),
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            None,
        )),
        expected: super::super::run::expect("restore-published:publish", 4)
            .published()
            .measured()
            .observed(),
    }
}

/// A restored graph that omits an edge is refused and never published.
pub(super) fn restore_graph_missing_edge() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-graph-edge-missing",
        fault: "corruption",
        config: super::super::adapter::Config {
            staged: Some(neural_stream_memory_ir_core::recovery::StagedRestore {
                graph_identity: super::super::sample::identity(0x14),
                corruption: neural_stream_memory_ir_core::recovery::CorruptionControl {
                    injected: 1,
                    detected: 1,
                    missing_edges: 1,
                },
                ..staged_default()
            }),
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("refused:refuse", 3)
            .timed()
            .refused("graph-closure-mismatch"),
    }
}

/// A negative-corruption control that misses an injected fault is refused.
pub(super) fn restore_corruption_undetected() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-corruption-undetected",
        fault: "corruption",
        config: super::super::adapter::Config {
            staged: Some(neural_stream_memory_ir_core::recovery::StagedRestore {
                corruption: neural_stream_memory_ir_core::recovery::CorruptionControl {
                    injected: 2,
                    detected: 1,
                    missing_edges: 0,
                },
                ..staged_default()
            }),
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("refused:refuse", 3)
            .timed()
            .refused("corruption-control-failed"),
    }
}

/// An interrupted staging never publishes and never claims an epoch.
pub(super) fn restore_interrupted() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-interrupted",
        fault: "restore-interruption",
        config: super::super::adapter::Config {
            staging: super::super::sample::Staging::Interrupted,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("refused:refuse", 3)
            .timed()
            .refused("staging-interrupted"),
    }
}

/// A missing backup copy observes nothing and records no receipt.
pub(super) fn restore_missing_backup() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-missing-backup",
        fault: "backup-missing",
        config: super::super::adapter::Config {
            staging: super::super::sample::Staging::Failed,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("error:port-adapter", 2).unreceipted(),
    }
}

/// Expired authority refuses publication while staging stays isolated.
pub(super) fn restore_stale_authority() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-stale-authority",
        fault: "stale-authority",
        config: super::super::adapter::Config::passed(),
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::expired_authority()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("refused:refuse", 3)
            .timed()
            .refused("authority-expired"),
    }
}

/// Staging that is not isolated is refused.
pub(super) fn restore_not_isolated() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-not-isolated",
        fault: "in-place-restore-attempt",
        config: super::super::adapter::Config {
            staged: Some(neural_stream_memory_ir_core::recovery::StagedRestore {
                is_isolated: false,
                ..staged_default()
            }),
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("refused:refuse", 3)
            .timed()
            .refused("staging-not-isolated"),
    }
}

/// A publication observed only as uncertain never claims a restored epoch.
pub(super) fn restore_publication_uncertain() -> super::super::run::CaseInput {
    super::super::run::CaseInput {
        id: "restore-publication-uncertain",
        fault: "publication-uncertain",
        config: super::super::adapter::Config {
            publication: super::super::sample::Publication::Uncertain,
            ..super::super::adapter::Config::passed()
        },
        drive: super::super::run::Drive::Restore(super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        )),
        expected: super::super::run::expect("publication-stopped:stage", 4)
            .published()
            .timed()
            .refused("publication-not-published"),
    }
}

/// Return the matching staged facts with one field overridden by the caller.
pub(super) fn staged_default() -> neural_stream_memory_ir_core::recovery::StagedRestore {
    neural_stream_memory_ir_core::recovery::StagedRestore {
        content_identity: super::super::sample::identity(0x11),
        graph_identity: super::super::sample::identity(0x12),
        history_identity: super::super::sample::identity(0x13),
        policy_identity: super::super::sample::identity(0x41),
        is_isolated: true,
        targets_active_repository: false,
        retention: super::super::sample::schedule(),
        corruption: neural_stream_memory_ir_core::recovery::CorruptionControl {
            injected: 2,
            detected: 2,
            missing_edges: 0,
        },
    }
}
