//! Stable labels for recovery vocabulary and observed outcomes.

/// Return the stable label of one reviewed retention class.
pub(super) const fn retention_label(
    value: neural_stream_memory_ir_core::recovery::RetentionClass,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::RetentionClass::Scheduled { .. } => "scheduled",
        neural_stream_memory_ir_core::recovery::RetentionClass::Held { .. } => "held",
        neural_stream_memory_ir_core::recovery::RetentionClass::Indefinite => "indefinite",
    }
}

/// Return the stable label of one enumerated copy.
pub(super) fn copy_label(copy: neural_stream_memory_ir_core::recovery::CopyRef) -> String {
    alloc_label(copy_role_label(copy.role), copy.copy_identity)
}

/// Return the stable label of one copy role.
pub(super) const fn copy_role_label(
    value: neural_stream_memory_ir_core::recovery::CopyRole,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::CopyRole::Backup => "backup",
        neural_stream_memory_ir_core::recovery::CopyRole::Replica => "replica",
    }
}

/// Return one `role:identity` copy label.
pub(super) fn alloc_label(
    role: &'static str,
    identity: neural_stream_memory_ir_core::recovery::CopyIdentity,
) -> String {
    format!(
        "{role}:{}",
        super::evidence::identity_hex(identity.content_identity())
    )
}

/// Return the stable label of one backup refusal.
pub(super) const fn backup_refusal_label(
    value: neural_stream_memory_ir_core::recovery::BackupRefusal,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::BackupRefusal::MissingKeyIdentity => {
            "missing-key-identity"
        }
        neural_stream_memory_ir_core::recovery::BackupRefusal::UnverifiedCopy => "unverified-copy",
        neural_stream_memory_ir_core::recovery::BackupRefusal::MissingCreationObservation => {
            "missing-creation-observation"
        }
        neural_stream_memory_ir_core::recovery::BackupRefusal::RetentionNotPermitted => {
            "retention-not-permitted"
        }
        neural_stream_memory_ir_core::recovery::BackupRefusal::RetentionExpired => {
            "retention-expired"
        }
    }
}

/// Return the stable label of one restore refusal.
pub(super) const fn restore_refusal_label(
    value: neural_stream_memory_ir_core::recovery::RestoreRefusal,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::RestoreRefusal::StagingNotIsolated => {
            "staging-not-isolated"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::TargetsActiveRepository => {
            "targets-active-repository"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::CanonicalIdentityMismatch => {
            "canonical-identity-mismatch"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::GraphClosureMismatch => {
            "graph-closure-mismatch"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::HistoryMismatch => {
            "history-mismatch"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::PolicyIncompatible => {
            "policy-incompatible"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::RetentionInadmissible => {
            "retention-inadmissible"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::CorruptionControlFailed => {
            "corruption-control-failed"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::MissingAuthority => {
            "missing-authority"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::AuthorityExpired => {
            "authority-expired"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::AuthorityDenied => {
            "authority-denied"
        }
        neural_stream_memory_ir_core::recovery::RestoreRefusal::MissingClock => "missing-clock",
    }
}

/// Return the stable label of one stale-replica reason.
pub(super) const fn stale_reason_label(
    value: neural_stream_memory_ir_core::recovery::StaleReason,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::StaleReason::MissingLagObservation => {
            "missing-lag-observation"
        }
        neural_stream_memory_ir_core::recovery::StaleReason::NotAtActiveEpoch => {
            "not-at-active-epoch"
        }
        neural_stream_memory_ir_core::recovery::StaleReason::LagExceedsPolicy => {
            "lag-exceeds-policy"
        }
        neural_stream_memory_ir_core::recovery::StaleReason::NotReadOnly => "not-read-only",
        neural_stream_memory_ir_core::recovery::StaleReason::MissingClock => "missing-clock",
    }
}

/// Return the stable label of one failover stop.
pub(super) const fn failover_stop_label(
    value: neural_stream_memory_ir_core::recovery::FailoverStop,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::FailoverStop::MissingAuthority => {
            "missing-authority"
        }
        neural_stream_memory_ir_core::recovery::FailoverStop::AuthorityStale => "authority-stale",
        neural_stream_memory_ir_core::recovery::FailoverStop::AuthorityDenied => "authority-denied",
        neural_stream_memory_ir_core::recovery::FailoverStop::FencingUnknown => "fencing-unknown",
        neural_stream_memory_ir_core::recovery::FailoverStop::FencingFailed => "fencing-failed",
        neural_stream_memory_ir_core::recovery::FailoverStop::FencingWriterMismatch => {
            "fencing-writer-mismatch"
        }
        neural_stream_memory_ir_core::recovery::FailoverStop::ReplicaNotAdmitted => {
            "replica-not-admitted"
        }
        neural_stream_memory_ir_core::recovery::FailoverStop::ReplicaNotReadOnly => {
            "replica-not-read-only"
        }
    }
}

/// Return the stable label of one propagation refusal.
pub(super) const fn propagation_refusal_label(
    value: neural_stream_memory_ir_core::recovery::PropagationRefusal,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::PropagationRefusal::MissingClock => "missing-clock",
    }
}

/// Return the stable label of one copy operation.
pub(super) const fn copy_operation_label(
    value: neural_stream_memory_ir_core::recovery::CopyOperation,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::CopyOperation::Purge => "purge",
        neural_stream_memory_ir_core::recovery::CopyOperation::Withdraw => "withdraw",
        neural_stream_memory_ir_core::recovery::CopyOperation::EnforceRetention => {
            "enforce-retention"
        }
    }
}

/// Return the stable label of one observed copy outcome.
pub(super) const fn copy_outcome_label(
    value: neural_stream_memory_ir_core::recovery::CopyOutcome,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::recovery::CopyOutcome::Purged => "purged",
        neural_stream_memory_ir_core::recovery::CopyOutcome::Withdrawn => "withdrawn",
        neural_stream_memory_ir_core::recovery::CopyOutcome::Retained { .. } => "retained",
        neural_stream_memory_ir_core::recovery::CopyOutcome::Failed => "failed",
        neural_stream_memory_ir_core::recovery::CopyOutcome::Uncertain => "uncertain",
    }
}

/// Return the stable label of one terminal recovery status.
///
/// Every variant is named explicitly so a new status forces a label decision
/// here instead of falling through a wildcard.
pub(super) const fn status_label(value: super::evidence::Status) -> &'static str {
    match value {
        super::evidence::Status::Planned => "planned",
        super::evidence::Status::BackupObserved => "backup-observed",
        super::evidence::Status::Refused => "refused",
        super::evidence::Status::Staged => "staged",
        super::evidence::Status::RestorePublished => "restore-published",
        super::evidence::Status::PublicationStopped => "publication-stopped",
        super::evidence::Status::ReplicaServed => "replica-served",
        super::evidence::Status::ReplicaWriteDenied => "replica-write-denied",
        super::evidence::Status::ReplicaStale => "replica-stale",
        super::evidence::Status::FailedOver => "failed-over",
        super::evidence::Status::FailoverStopped => "failover-stopped",
        super::evidence::Status::CopiesComplete => "copies-complete",
        super::evidence::Status::CopiesIncomplete => "copies-incomplete",
        super::evidence::Status::CopiesWithheld => "copies-withheld",
    }
}

/// Return the stable label of one observed repository phase.
pub(super) const fn phase_label(
    value: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> &'static str {
    match value {
        neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared => "prepared",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Committed => "committed",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published => "published",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged => "acknowledged",
        neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit => {
            "failed-before-commit"
        }
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed => {
            "publication-failed"
        }
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain => {
            "publication-uncertain"
        }
    }
}

#[cfg(test)]
mod tests {
    use neural_stream_memory_ir_core::recovery as domain;

    // Pin stable serialization labels for every retention class.
    #[test]
    fn retention_classes_keep_distinct_wire_labels() {
        let cases = [
            (
                domain::RetentionClass::Scheduled { expires_at: 10 },
                "scheduled",
            ),
            (
                domain::RetentionClass::Held {
                    hold_identity:
                        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                            [1; 32],
                        ),
                },
                "held",
            ),
            (domain::RetentionClass::Indefinite, "indefinite"),
        ];
        for (retention, expected) in cases {
            assert_eq!(super::retention_label(retention), expected);
        }
    }

    // Pin the stable role labels used to identify enumerated copies.
    #[test]
    fn copy_roles_keep_distinct_wire_labels() {
        assert_eq!(super::copy_role_label(domain::CopyRole::Backup), "backup");
        assert_eq!(super::copy_role_label(domain::CopyRole::Replica), "replica");
    }

    // Pin stable labels for every stale-replica refusal reason.
    #[test]
    fn stale_replica_reasons_keep_distinct_wire_labels() {
        let cases = [
            (
                domain::StaleReason::MissingLagObservation,
                "missing-lag-observation",
            ),
            (domain::StaleReason::NotAtActiveEpoch, "not-at-active-epoch"),
            (domain::StaleReason::LagExceedsPolicy, "lag-exceeds-policy"),
            (domain::StaleReason::NotReadOnly, "not-read-only"),
            (domain::StaleReason::MissingClock, "missing-clock"),
        ];
        for (reason, expected) in cases {
            assert_eq!(super::stale_reason_label(reason), expected);
        }
    }

    // Pin stable labels for every failover-stop reason.
    #[test]
    fn failover_stops_keep_distinct_wire_labels() {
        let cases = [
            (domain::FailoverStop::MissingAuthority, "missing-authority"),
            (domain::FailoverStop::AuthorityStale, "authority-stale"),
            (domain::FailoverStop::AuthorityDenied, "authority-denied"),
            (domain::FailoverStop::FencingUnknown, "fencing-unknown"),
            (domain::FailoverStop::FencingFailed, "fencing-failed"),
            (
                domain::FailoverStop::FencingWriterMismatch,
                "fencing-writer-mismatch",
            ),
            (
                domain::FailoverStop::ReplicaNotAdmitted,
                "replica-not-admitted",
            ),
            (
                domain::FailoverStop::ReplicaNotReadOnly,
                "replica-not-read-only",
            ),
        ];
        for (stop, expected) in cases {
            assert_eq!(super::failover_stop_label(stop), expected);
        }
    }

    // Pin the stable action labels used for copy propagation.
    #[test]
    fn copy_operations_keep_distinct_wire_labels() {
        let cases = [
            (domain::CopyOperation::Purge, "purge"),
            (domain::CopyOperation::Withdraw, "withdraw"),
            (domain::CopyOperation::EnforceRetention, "enforce-retention"),
        ];
        for (operation, expected) in cases {
            assert_eq!(super::copy_operation_label(operation), expected);
        }
    }

    // Pin the stable labels for all observed outcomes of a copy operation.
    #[test]
    fn copy_outcomes_keep_distinct_wire_labels() {
        let cases = [
            (domain::CopyOutcome::Purged, "purged"),
            (domain::CopyOutcome::Withdrawn, "withdrawn"),
            (
                domain::CopyOutcome::Retained {
                    retention: domain::RetentionClass::Indefinite,
                },
                "retained",
            ),
            (domain::CopyOutcome::Failed, "failed"),
            (domain::CopyOutcome::Uncertain, "uncertain"),
        ];
        for (outcome, expected) in cases {
            assert_eq!(super::copy_outcome_label(outcome), expected);
        }
    }

    // Pin the stable label of every terminal status, and that it is the label the receipt
    // serializes, so the campaign rows and the sealed receipts name each status alike.
    #[test]
    fn statuses_keep_their_serialized_wire_labels() {
        use super::super::evidence::Status;

        let cases = [
            (Status::Planned, "planned"),
            (Status::BackupObserved, "backup-observed"),
            (Status::Refused, "refused"),
            (Status::Staged, "staged"),
            (Status::RestorePublished, "restore-published"),
            (Status::PublicationStopped, "publication-stopped"),
            (Status::ReplicaServed, "replica-served"),
            (Status::ReplicaWriteDenied, "replica-write-denied"),
            (Status::ReplicaStale, "replica-stale"),
            (Status::FailedOver, "failed-over"),
            (Status::FailoverStopped, "failover-stopped"),
            (Status::CopiesComplete, "copies-complete"),
            (Status::CopiesIncomplete, "copies-incomplete"),
            (Status::CopiesWithheld, "copies-withheld"),
        ];
        for (status, expected) in cases {
            assert_eq!(super::status_label(status), expected);
            assert_eq!(
                serde_json::to_string(&status).unwrap(),
                format!("\"{expected}\"")
            );
        }
    }

    // Pin the stable names for every repository publication phase.
    #[test]
    fn repository_phases_keep_distinct_wire_labels() {
        use neural_stream_memory_ir_store_core::store::ObservedPhase;

        let cases = [
            (ObservedPhase::Prepared, "prepared"),
            (ObservedPhase::Committed, "committed"),
            (ObservedPhase::Published, "published"),
            (ObservedPhase::Acknowledged, "acknowledged"),
            (ObservedPhase::FailedBeforeCommit, "failed-before-commit"),
            (ObservedPhase::PublicationFailed, "publication-failed"),
            (ObservedPhase::PublicationUncertain, "publication-uncertain"),
        ];
        for (phase, expected) in cases {
            assert_eq!(super::phase_label(phase), expected);
        }
    }
}
