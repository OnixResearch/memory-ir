//! Stable labels for retention vocabulary and observed outcomes.

/// Return the stable label of one denial.
pub(super) fn denial_label(value: neural_stream_memory_ir_core::retention::Denial) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::Denial::MissingPurpose => "missing-purpose",
        neural_stream_memory_ir_core::retention::Denial::MissingClock => "missing-clock",
        neural_stream_memory_ir_core::retention::Denial::MissingAuthority => "missing-authority",
        neural_stream_memory_ir_core::retention::Denial::AuthorityDenied => "authority-denied",
        neural_stream_memory_ir_core::retention::Denial::AuthorityExpired => "authority-expired",
        neural_stream_memory_ir_core::retention::Denial::UnknownHold => "unknown-hold",
    }
}

/// Return the stable label of one sensitivity class.
pub(super) fn sensitivity_label(
    value: neural_stream_memory_ir_core::retention::SensitivityClass,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::SensitivityClass::Public => "public",
        neural_stream_memory_ir_core::retention::SensitivityClass::Restricted => "restricted",
        neural_stream_memory_ir_core::retention::SensitivityClass::SecretDetected { .. } => {
            "secret-detected"
        }
    }
}

/// Return the stable label of one artifact family.
pub(super) fn kind_label(
    value: &neural_stream_memory_ir_contracts_core::ArtifactKind,
) -> &'static str {
    match value {
        neural_stream_memory_ir_contracts_core::ArtifactKind::Evidence => "evidence",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Episode => "episode",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Claim => "claim",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Hypothesis => "hypothesis",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Rule => "rule",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Skill => "skill",
        neural_stream_memory_ir_contracts_core::ArtifactKind::ParametricPatch => "parametric-patch",
        neural_stream_memory_ir_contracts_core::ArtifactKind::ActivationImage => "activation-image",
        neural_stream_memory_ir_contracts_core::ArtifactKind::Other(_) => "other",
    }
}

/// Return the stable label of one deletion lifecycle state.
pub(super) fn lifecycle_label(
    value: neural_stream_memory_ir_core::retention::DeletionState,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::DeletionState::Retained => "retained",
        neural_stream_memory_ir_core::retention::DeletionState::Evicted => "evicted",
        neural_stream_memory_ir_core::retention::DeletionState::Withdrawn => "withdrawn",
        neural_stream_memory_ir_core::retention::DeletionState::Projected => "projected",
        neural_stream_memory_ir_core::retention::DeletionState::Purged => "purged",
    }
}

/// Return the stable label of one location class.
pub(super) fn location_label(
    value: neural_stream_memory_ir_core::retention::LocationClass,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::LocationClass::Primary => "primary",
        neural_stream_memory_ir_core::retention::LocationClass::Cache => "cache",
        neural_stream_memory_ir_core::retention::LocationClass::Replica => "replica",
        neural_stream_memory_ir_core::retention::LocationClass::Backup => "backup",
        neural_stream_memory_ir_core::retention::LocationClass::Export => "export",
        neural_stream_memory_ir_core::retention::LocationClass::Queue => "queue",
    }
}

/// Return the stable label of one planned location action.
pub(super) fn action_label(
    value: neural_stream_memory_ir_core::retention::LocationAction,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::LocationAction::Evict => "evict",
        neural_stream_memory_ir_core::retention::LocationAction::Purge => "purge",
    }
}

/// Return the stable label of one recorded derivative disposition.
pub(super) fn disposition_label(
    value: &neural_stream_memory_ir_core::retention::DerivativeDisposition,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::retention::DerivativeDisposition::Rebuilt { .. } => "rebuilt",
        neural_stream_memory_ir_core::retention::DerivativeDisposition::RoutingDisabledOnly => {
            "routing-disabled-only"
        }
        neural_stream_memory_ir_core::retention::DerivativeDisposition::RoutingUnresolved => {
            "routing-unresolved"
        }
    }
}

/// Return the stable label of one observed deletion outcome.
pub(super) fn outcome_label(value: super::ports::DeletionOutcome) -> &'static str {
    if matches!(value, super::ports::DeletionOutcome::Succeeded) {
        "succeeded"
    } else if matches!(value, super::ports::DeletionOutcome::Failed) {
        "failed"
    } else if matches!(value, super::ports::DeletionOutcome::Uncertain) {
        "uncertain"
    } else {
        "unavailable"
    }
}

/// Return the stable label of one terminal retention status.
pub(super) fn status_label(value: super::evidence::Status) -> &'static str {
    if matches!(value, super::evidence::Status::Retained) {
        "retained"
    } else if matches!(value, super::evidence::Status::Refused) {
        "refused"
    } else if matches!(value, super::evidence::Status::Withdrawn) {
        "withdrawn"
    } else if matches!(value, super::evidence::Status::WithdrawalRequired) {
        "withdrawal-required"
    } else if matches!(value, super::evidence::Status::RedactionRequired) {
        "redaction-required"
    } else if matches!(value, super::evidence::Status::CacheEvicted) {
        "cache-evicted"
    } else if matches!(value, super::evidence::Status::PayloadPurged) {
        "payload-purged"
    } else if matches!(value, super::evidence::Status::DeletionIncomplete) {
        "deletion-incomplete"
    } else {
        "purge-blocked"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    // Pin every denial label exposed in a retention receipt.
    fn denial_labels_are_stable() {
        use neural_stream_memory_ir_core::retention::Denial;

        for (value, expected) in [
            (Denial::MissingPurpose, "missing-purpose"),
            (Denial::MissingClock, "missing-clock"),
            (Denial::MissingAuthority, "missing-authority"),
            (Denial::AuthorityDenied, "authority-denied"),
            (Denial::AuthorityExpired, "authority-expired"),
            (Denial::UnknownHold, "unknown-hold"),
        ] {
            assert_eq!(super::denial_label(value), expected);
        }
    }

    #[test]
    // Pin sensitivity labels without collapsing public and restricted payloads.
    fn sensitivity_labels_are_stable() {
        use neural_stream_memory_ir_core::retention::SensitivityClass;

        assert_eq!(super::sensitivity_label(SensitivityClass::Public), "public");
        assert_eq!(
            super::sensitivity_label(SensitivityClass::Restricted),
            "restricted"
        );
        assert_eq!(
            super::sensitivity_label(SensitivityClass::SecretDetected {
                detector: crate::retention::test_support::identity(0x31),
            }),
            "secret-detected"
        );
    }

    #[test]
    // Pin every artifact family label used in receipts and effect records.
    fn artifact_kind_labels_are_stable() {
        use neural_stream_memory_ir_contracts_core::ArtifactKind;

        for (value, expected) in [
            (ArtifactKind::Evidence, "evidence"),
            (ArtifactKind::Episode, "episode"),
            (ArtifactKind::Claim, "claim"),
            (ArtifactKind::Hypothesis, "hypothesis"),
            (ArtifactKind::Rule, "rule"),
            (ArtifactKind::Skill, "skill"),
            (ArtifactKind::ParametricPatch, "parametric-patch"),
            (ArtifactKind::ActivationImage, "activation-image"),
            (ArtifactKind::Other(String::from("extension")), "other"),
        ] {
            assert_eq!(super::kind_label(&value), expected);
        }
    }

    #[test]
    // Pin every lifecycle label carried by a retention decision.
    fn lifecycle_labels_are_stable() {
        use neural_stream_memory_ir_core::retention::DeletionState;

        for (value, expected) in [
            (DeletionState::Retained, "retained"),
            (DeletionState::Evicted, "evicted"),
            (DeletionState::Withdrawn, "withdrawn"),
            (DeletionState::Projected, "projected"),
            (DeletionState::Purged, "purged"),
        ] {
            assert_eq!(super::lifecycle_label(value), expected);
        }
    }

    #[test]
    // Pin every physical location label in per-copy deletion records.
    fn location_labels_are_stable() {
        use neural_stream_memory_ir_core::retention::LocationClass;

        for (value, expected) in [
            (LocationClass::Primary, "primary"),
            (LocationClass::Cache, "cache"),
            (LocationClass::Replica, "replica"),
            (LocationClass::Backup, "backup"),
            (LocationClass::Export, "export"),
            (LocationClass::Queue, "queue"),
        ] {
            assert_eq!(super::location_label(value), expected);
        }
    }

    #[test]
    // Pin the two allowed location operations exposed by the deletion plan.
    fn action_labels_are_stable() {
        use neural_stream_memory_ir_core::retention::LocationAction;

        assert_eq!(super::action_label(LocationAction::Evict), "evict");
        assert_eq!(super::action_label(LocationAction::Purge), "purge");
    }
}
