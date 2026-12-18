//! Explicit fixture facts for the bounded disaster-recovery campaign.

pub(super) mod observation;
pub(super) mod requests;

/// Configured backup adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Backup {
    /// The adapter accepted the request and observed no completion.
    Unobserved,
    /// The adapter observed a complete verified copy.
    Complete,
    /// The adapter observed an incomplete copy.
    Partial,
    /// The adapter completion is an unmapped infrastructure snapshot.
    ProviderSnapshot,
    /// The adapter failed.
    Failed,
}

/// Configured replica adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Replica {
    /// Fresh at the active epoch within the admitted lag.
    Fresh,
    /// At the active epoch, with a lag beyond the admitted bound.
    StaleLag,
    /// Within the admitted lag, but bound to another epoch than the active one.
    BehindEpoch,
    /// No lag observation was reported.
    MissingLag,
    /// The replica no longer observes itself read-only.
    Writable,
    /// The replica is at the active epoch with a lag exactly at the bound.
    AtBound,
}

/// Configured fencing adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fencing {
    /// The adapter observed the prior writer stop accepting writes.
    Fenced,
    /// The adapter observed the prior writer still accepting writes.
    StillWriting,
    /// The fencing port failed, so the result is unknown.
    Unobserved,
}

/// Configured role-transition adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Transition {
    /// The adapter observed the exact admitted transition.
    Confirmed,
    /// The adapter observed completion for a different writer.
    Mismatched,
    /// The transition port failed.
    Failed,
}

/// Configured staging adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Staging {
    /// The adapter observed isolated staging complete and matching.
    Complete,
    /// The adapter observed the staging interrupted before identity checks.
    Interrupted,
    /// The staging port failed, so no copy was observed at all.
    Failed,
}

/// Configured publication adapter behaviour.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Publication {
    /// The active pointer observed publication.
    Published,
    /// Active-pointer visibility may have committed but durability is uncertain.
    Uncertain,
}

/// One enumerated copy with its configured adapter outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CopyBehaviour {
    /// The adapter observes the requested outcome.
    Honours,
    /// The adapter observes the payload retained under an admitted schedule.
    Retains,
    /// The adapter cannot determine the outcome.
    Uncertain,
}

/// Return one synthetic content identity.
pub(super) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Reviewed recovery policy used by the campaign.
pub(super) const fn policy() -> neural_stream_memory_ir_core::recovery::BackupPolicy {
    neural_stream_memory_ir_core::recovery::BackupPolicy {
        policy_identity: identity(0x41),
        allows_plaintext: false,
        permits_indefinite_retention: true,
        max_copies: 8,
        max_lag_epochs: 2,
    }
}

/// The active epoch observed by every drill.
pub(super) const fn active_epoch() -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(0x31))
}

/// The byte of the active epoch observed by every drill.
pub(super) const ACTIVE_EPOCH_BYTE: u8 = 0x31;

/// The byte of the epoch bound by the campaign backup.
pub(super) const BACKUP_EPOCH_BYTE: u8 = 0x32;

/// Exact epoch and canonical identities bound by one epoch byte.
///
/// The active epoch has no observed parent in this campaign, so no binding
/// names its own epoch as parent.
pub(super) const fn binding(
    epoch_byte: u8,
) -> neural_stream_memory_ir_core::recovery::EpochBinding {
    let parent = if epoch_byte == ACTIVE_EPOCH_BYTE {
        None
    } else {
        Some(active_epoch())
    };
    neural_stream_memory_ir_core::recovery::EpochBinding {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(
            epoch_byte,
        )),
        parent,
        content_identity: identity(0x11),
        graph_identity: identity(0x12),
        history_identity: identity(0x13),
    }
}

/// Current authority that may publish a restore but not change the role.
pub(super) const fn authority_publish() -> neural_stream_memory_ir_core::recovery::AuthorityFacts {
    neural_stream_memory_ir_core::recovery::AuthorityFacts {
        decision_identity: identity(0x51),
        can_transition_role: false,
        can_publish_restore: true,
        observed_at: AUTHORITY_OBSERVED_AT,
        valid_until: AUTHORITY_VALID_UNTIL,
    }
}

/// Current authority that may change the role but not publish a restore.
pub(super) const fn authority_transition() -> neural_stream_memory_ir_core::recovery::AuthorityFacts
{
    neural_stream_memory_ir_core::recovery::AuthorityFacts {
        decision_identity: identity(0x51),
        can_transition_role: true,
        can_publish_restore: false,
        observed_at: AUTHORITY_OBSERVED_AT,
        valid_until: AUTHORITY_VALID_UNTIL,
    }
}

/// Authority whose window ends before the drill clock.
pub(super) const fn expired_authority() -> neural_stream_memory_ir_core::recovery::AuthorityFacts {
    neural_stream_memory_ir_core::recovery::AuthorityFacts {
        decision_identity: identity(0x52),
        can_transition_role: true,
        can_publish_restore: true,
        observed_at: 100,
        valid_until: 200,
    }
}

const AUTHORITY_OBSERVED_AT: i64 = 2_000;
const AUTHORITY_VALID_UNTIL: i64 = 9_000;

/// The drill clock.
pub(super) const fn now() -> i64 {
    4_000
}

/// The drill clock window used by measured restores.
pub(super) const fn window() -> neural_stream_memory_ir_core::recovery::ClockWindow {
    neural_stream_memory_ir_core::recovery::ClockWindow {
        started_at: 3_900,
        finished_at: 4_004,
    }
}

/// Recovery-point positions for one restored epoch behind the lost position.
pub(super) const fn point() -> neural_stream_memory_ir_core::recovery::PointObservation {
    neural_stream_memory_ir_core::recovery::PointObservation {
        lost_from: neural_stream_memory_ir_core::recovery::EpochPosition {
            epoch: active_epoch(),
            sequence: 7,
        },
        restored_to: neural_stream_memory_ir_core::recovery::EpochPosition {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                identity(0x31),
            ),
            sequence: 5,
        },
    }
}

/// Retry identities for one drill.
pub(super) const fn retry(byte: u8) -> super::super::Retry {
    super::super::Retry {
        idempotency_identity: identity(byte),
        request_identity: identity(byte.wrapping_add(1)),
    }
}

/// The campaign encryption-key identity.
pub(super) const fn key() -> neural_stream_memory_ir_core::recovery::KeyIdentity {
    neural_stream_memory_ir_core::recovery::KeyIdentity::from_content(identity(0x24))
}

/// A reviewed schedule that outlives the drill clock.
pub(super) const fn schedule() -> neural_stream_memory_ir_core::recovery::RetentionClass {
    neural_stream_memory_ir_core::recovery::RetentionClass::Scheduled { expires_at: 8_000 }
}

/// A reviewed schedule that already expired at the creation observation.
pub(super) const fn expired_schedule() -> neural_stream_memory_ir_core::recovery::RetentionClass {
    neural_stream_memory_ir_core::recovery::RetentionClass::Scheduled { expires_at: 1_900 }
}

/// Integrity facts for a complete verified copy.
pub(super) const fn verified(
    artifact_count: u64,
) -> neural_stream_memory_ir_core::recovery::IntegrityFacts {
    neural_stream_memory_ir_core::recovery::IntegrityFacts {
        is_content_verified: true,
        is_graph_verified: true,
        is_history_verified: true,
        has_complete_bytes: true,
        artifact_count,
        edge_count: 3,
    }
}

/// Integrity facts for an incomplete copy.
pub(super) const fn incomplete() -> neural_stream_memory_ir_core::recovery::IntegrityFacts {
    neural_stream_memory_ir_core::recovery::IntegrityFacts {
        is_content_verified: true,
        is_graph_verified: false,
        is_history_verified: true,
        has_complete_bytes: false,
        artifact_count: 2,
        edge_count: 1,
    }
}

/// The prior writer fenced by the campaign.
pub(super) const fn prior_writer() -> neural_stream_memory_ir_core::recovery::WriterIdentity {
    neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(identity(0x63))
}

/// One enumerated copy with a declared retention class.
pub(super) const fn copy(
    byte: u8,
    role: neural_stream_memory_ir_core::recovery::CopyRole,
) -> neural_stream_memory_ir_core::recovery::CopyFacts {
    neural_stream_memory_ir_core::recovery::CopyFacts {
        copy_identity: neural_stream_memory_ir_core::recovery::CopyIdentity::from_content(
            identity(byte),
        ),
        role,
        retention: schedule(),
        outcome: None,
    }
}

/// The campaign payload identity.
pub(super) const fn payload() -> neural_stream_memory_ir_core::recovery::CopyIdentity {
    neural_stream_memory_ir_core::recovery::CopyIdentity::from_content(identity(0x71))
}

/// The campaign hold identity.
pub(super) const fn hold() -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    identity(0x72)
}
