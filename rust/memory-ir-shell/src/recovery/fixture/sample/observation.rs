//! Observed replica facts for the bounded disaster-recovery campaign.
//!
//! The campaign reports only the replica facts it configured. A missing lag
//! observation stays missing, and a writable replica is never reported as
//! read-only.

/// Observed replica facts for one configured behaviour.
pub(in crate::recovery::fixture) const fn replica_facts(
    behaviour: super::Replica,
) -> neural_stream_memory_ir_core::recovery::ReplicaFacts {
    neural_stream_memory_ir_core::recovery::ReplicaFacts {
        replica_identity: neural_stream_memory_ir_core::recovery::ReplicaIdentity::from_content(
            super::identity(0x61),
        ),
        binding: super::binding(replica_epoch_byte(behaviour)),
        source_writer: neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(
            super::identity(0x62),
        ),
        lag: replica_lag(behaviour),
        is_read_only: !matches!(behaviour, super::Replica::Writable),
    }
}

/// The epoch one configured replica holds, as a byte.
pub(super) const fn replica_epoch_byte(behaviour: super::Replica) -> u8 {
    if matches!(behaviour, super::Replica::BehindEpoch) {
        return 0x33;
    }
    super::ACTIVE_EPOCH_BYTE
}

/// The lag one configured replica reports.
pub(super) const fn replica_lag(
    behaviour: super::Replica,
) -> Option<neural_stream_memory_ir_core::recovery::LagObservation> {
    if matches!(behaviour, super::Replica::Fresh) {
        Some(neural_stream_memory_ir_core::recovery::LagObservation {
            epochs_behind: 0,
            observed_at: 3_500,
        })
    } else if matches!(behaviour, super::Replica::AtBound) {
        Some(neural_stream_memory_ir_core::recovery::LagObservation {
            epochs_behind: 2,
            observed_at: 3_500,
        })
    } else if matches!(behaviour, super::Replica::StaleLag) {
        Some(neural_stream_memory_ir_core::recovery::LagObservation {
            epochs_behind: 5,
            observed_at: 3_500,
        })
    } else if matches!(behaviour, super::Replica::BehindEpoch) {
        Some(neural_stream_memory_ir_core::recovery::LagObservation {
            epochs_behind: 1,
            observed_at: 3_500,
        })
    } else {
        None
    }
}
