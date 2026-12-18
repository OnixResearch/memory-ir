/// Decide admission from explicit in-memory facts without performing an effect.
#[must_use]
pub fn decide(
    command: super::model::AdmitEvidenceCommand,
    policy: super::model::Policy,
) -> super::outcome::Decision {
    if let Err(reason) = super::checks::command_shape(&command, policy) {
        return reject(command.admission_identity, reason);
    }
    debug_assert_eq!(command.policy_identity, policy.policy_identity);
    debug_assert!(!command.artifact_id.as_str().is_empty());
    let classification = super::replay::classify(&command);
    if let super::replay::Classification::Exact(prior) = &classification {
        return super::outcome::Decision::Replay(super::outcome::Replayed {
            receipt_identity: prior.receipt_identity,
            outcome: prior.outcome,
            event: super::outcome::Event::Replayed,
        });
    }
    if matches!(classification, super::replay::Classification::Conflicting) {
        return reject(
            command.admission_identity,
            super::outcome::Rejection::ConflictingReplay,
        );
    }
    if matches!(classification, super::replay::Classification::Duplicate) {
        return reject(
            command.admission_identity,
            super::outcome::Rejection::DuplicateContent,
        );
    }
    let duplicate_of =
        if let super::replay::Classification::DistinctDuplicate(artifact_id) = classification {
            Some(artifact_id)
        } else {
            None
        };
    if let Err(reason) = super::checks::current_authority(&command) {
        return reject(command.admission_identity, reason);
    }
    decide_sensitivity(command, policy, duplicate_of)
}

pub(super) fn decide_sensitivity(
    command: super::model::AdmitEvidenceCommand,
    policy: super::model::Policy,
    duplicate_of: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> super::outcome::Decision {
    debug_assert_eq!(command.policy_identity, policy.policy_identity);
    debug_assert!(policy.quarantine_restricted);
    if matches!(
        command.sensitivity,
        super::model::SensitivityFacts::SecretDetected { .. }
    ) {
        return quarantine(&command, super::outcome::QuarantineAction::RedactAndReadmit);
    }
    if matches!(
        command.sensitivity,
        super::model::SensitivityFacts::Restricted
    ) {
        return quarantine(&command, super::outcome::QuarantineAction::QuarantineOnly);
    }
    if let super::model::SensitivityFacts::Redacted {
        source_content_identity,
        redaction_identity,
        information_loss: _,
    } = command.sensitivity
    {
        if !policy.allow_redacted {
            return quarantine(&command, super::outcome::QuarantineAction::QuarantineOnly);
        }
        return accept(
            command,
            super::outcome::AcceptedSensitivity::Redacted {
                source_content_identity,
                redaction_identity,
            },
            duplicate_of,
        );
    }
    accept(
        command,
        super::outcome::AcceptedSensitivity::Public,
        duplicate_of,
    )
}

fn accept(
    command: super::model::AdmitEvidenceCommand,
    sensitivity: super::outcome::AcceptedSensitivity,
    duplicate_of: Option<neural_stream_memory_ir_contracts_core::ArtifactId>,
) -> super::outcome::Decision {
    let mut events = alloc::vec![super::outcome::Event::Accepted];
    if duplicate_of.is_some() {
        events.push(super::outcome::Event::DuplicateContentDistinguished);
    }
    debug_assert!(!events.is_empty());
    debug_assert_eq!(
        events.len(),
        1_usize.saturating_add(usize::from(duplicate_of.is_some()))
    );
    super::outcome::Decision::Accept(alloc::boxed::Box::new(
        super::outcome::EvidencePersistencePlan {
            admission_identity: command.admission_identity,
            artifact_id: command.artifact_id,
            content_identity: command.content_identity,
            payload: command.payload,
            role: command.role,
            source_identity: command.source.source_identity,
            provenance: command.provenance,
            provenance_identity: command.provenance_identity,
            temporal_identity: command.time.temporal_identity,
            sensitivity,
            idempotency_identity: command.idempotency_identity,
            repository_parent: command.repository_parent,
            policy_identity: command.policy_identity,
            authority_decision_identity: command.authority.decision_identity,
            duplicate_of,
            events,
        },
    ))
}

fn quarantine(
    command: &super::model::AdmitEvidenceCommand,
    action: super::outcome::QuarantineAction,
) -> super::outcome::Decision {
    super::outcome::Decision::Quarantine(super::outcome::QuarantinePlan {
        admission_identity: command.admission_identity,
        content_identity: command.content_identity,
        source_identity: command.source.source_identity,
        action,
        event: super::outcome::Event::Quarantined,
    })
}

fn reject(
    admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    reason: super::outcome::Rejection,
) -> super::outcome::Decision {
    super::outcome::Decision::Reject(super::outcome::RejectedEvidence {
        admission_identity,
        reason,
        event: super::outcome::Event::Rejected(reason),
    })
}
