mod support;

#[test]
fn raw_secret_and_restricted_input_produce_only_quarantine_plans() -> support::TestResult {
    let mut secret =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution)?;
    secret.sensitivity =
        neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: support::identity(80),
        };
    let mut restricted =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion)?;
    restricted.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    let decisions = [
        neural_stream_memory_ir_core::admission::decide(secret, support::policy()),
        neural_stream_memory_ir_core::admission::decide(restricted, support::policy()),
    ];
    assert!(matches!(
        decisions[0],
        neural_stream_memory_ir_core::admission::Decision::Quarantine(ref value)
            if value.action == neural_stream_memory_ir_core::admission::QuarantineAction::RedactAndReadmit
    ));
    assert!(matches!(
        decisions[1],
        neural_stream_memory_ir_core::admission::Decision::Quarantine(ref value)
            if value.action == neural_stream_memory_ir_core::admission::QuarantineAction::QuarantineOnly
    ));
    Ok(())
}

#[test]
fn redacted_content_requires_distinct_linkage_and_information_loss() -> support::TestResult {
    let role = neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution;
    let mut redacted = support::command(role)?;
    redacted.content_identity = support::identity(81);
    redacted.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Redacted {
        source_content_identity: support::identity(3),
        redaction_identity: support::identity(82),
        information_loss: true,
    };
    let accepted =
        neural_stream_memory_ir_core::admission::decide(redacted.clone(), support::policy());
    let mut invalid = redacted;
    invalid.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Redacted {
        source_content_identity: support::identity(81),
        redaction_identity: support::identity(82),
        information_loss: false,
    };
    let rejected = neural_stream_memory_ir_core::admission::decide(invalid, support::policy());
    assert!(matches!(
        accepted,
        neural_stream_memory_ir_core::admission::Decision::Accept(ref plan)
            if matches!(plan.sensitivity, neural_stream_memory_ir_core::admission::AcceptedSensitivity::Redacted { .. })
    ));
    assert!(matches!(
        rejected,
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::InvalidRedaction
    ));
    Ok(())
}

// The non-redacted destructuring fallback is unreachable: Public, Restricted,
// and SecretDetected return before every remaining value is necessarily Redacted.
// Each redaction clause and the detector identity are load-bearing on their own: a
// valid redaction differs from its source, carries a redaction identity, records
// information loss, and names the detector for raw secrets.
#[test]
fn each_redaction_clause_and_detector_identity_is_required() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, EvidenceInputRole, RejectedEvidence, Rejection, SensitivityFacts,
    };

    let valid = || -> SensitivityFacts {
        SensitivityFacts::Redacted {
            source_content_identity: support::identity(3),
            redaction_identity: support::identity(82),
            information_loss: true,
        }
    };
    let reason = |sensitivity: SensitivityFacts| -> Option<Rejection> {
        let mut command = support::command(EvidenceInputRole::Execution).unwrap();
        command.content_identity = support::identity(81);
        command.sensitivity = sensitivity;
        match decide(command, support::policy()) {
            Decision::Reject(RejectedEvidence { reason, .. }) => Some(reason),
            _ => None,
        }
    };

    assert_ne!(
        reason(valid()),
        Some(Rejection::InvalidRedaction),
        "the reference redaction must be admitted"
    );
    let redaction = |source: u8, redaction: u8, loss: bool| -> SensitivityFacts {
        SensitivityFacts::Redacted {
            source_content_identity: support::identity(source),
            redaction_identity: support::identity(redaction),
            information_loss: loss,
        }
    };
    for broken in [
        redaction(0, 82, true),
        redaction(81, 82, true),
        redaction(3, 0, true),
        redaction(3, 82, false),
    ] {
        assert_eq!(reason(broken), Some(Rejection::InvalidRedaction));
    }
    assert_eq!(
        reason(SensitivityFacts::SecretDetected {
            detector_identity: support::identity(0),
        }),
        Some(Rejection::MissingIdentity)
    );
    Ok(())
}

// A policy that does not allow redacted evidence quarantines it rather than
// accepting the replacement.
#[test]
fn redacted_evidence_is_quarantined_when_policy_disallows_it() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, EvidenceInputRole, QuarantineAction, SensitivityFacts,
    };

    let mut redacted = support::command(EvidenceInputRole::Execution)?;
    redacted.content_identity = support::identity(81);
    redacted.sensitivity = SensitivityFacts::Redacted {
        source_content_identity: support::identity(3),
        redaction_identity: support::identity(82),
        information_loss: true,
    };
    let mut policy = support::policy();
    policy.allow_redacted = false;
    let decision = decide(redacted, policy);
    assert!(matches!(
        decision,
        Decision::Quarantine(ref value)
            if value.action == QuarantineAction::QuarantineOnly
    ));
    Ok(())
}
