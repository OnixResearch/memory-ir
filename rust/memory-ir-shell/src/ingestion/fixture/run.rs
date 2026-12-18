/// Run the bounded deterministic evidence-input campaign.
pub fn evaluate_campaign()
-> Result<super::model::CampaignOutput, super::super::issue::OperationFailure> {
    let cases = vec![
        published()?,
        source_role_rejected()?,
        missing_authority()?,
        expired_authority()?,
        stale_input()?,
        duplicate_content()?,
        conflicting_replay()?,
        exact_replay()?,
        redacted_secret()?,
        restricted_quarantine()?,
        stale_parent()?,
        adapter_error()?,
        malformed_envelope()?,
    ];
    let is_all_passed = cases.iter().all(|row| row.passed);
    let case_count = u32::try_from(cases.len())
        .map_err(|_error| super::super::issue::OperationFailure::Fixture)?;
    debug_assert_eq!(case_count, 13);
    debug_assert!(!cases.is_empty());
    Ok(super::model::CampaignOutput {
        schema: "neural-stream.memory-evidence-admission-campaign.v1",
        verdict: if is_all_passed {
            "MEMORY_EVIDENCE_ADMISSION_CONFORMANT"
        } else {
            "MEMORY_EVIDENCE_ADMISSION_INCOMPLETE"
        },
        inbound_adapter: super::super::adapter::KAMACITE_SOURCE_ADAPTER,
        valence_revision: super::super::ports::VALENCE_REVISION,
        case_count,
        all_passed: is_all_passed,
        cases,
        non_claims: vec![
            "the campaign does not prove input or source truth",
            "redaction evidence records information loss and linkage only",
            "repository plans are not observed effects",
            "the campaign grants no signing execution or promotion authority",
        ],
    })
}

fn published() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    super::render::execute_row(super::render::ExecuteInput {
        id: "accepted-published",
        command: super::sample::command()?,
        final_admission: super::sample::identity(1),
        final_content: super::sample::identity(3),
        expected: super::render::Expected {
            outcome: "published",
            atomic_calls: 1,
            quarantine_calls: 0,
            redaction_calls: 0,
        },
    })
}

fn source_role_rejected() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.source.role = neural_stream_memory_ir_core::admission::SourceRole::Model;
    super::render::rejection_row(super::render::RejectionInput {
        id: "false-source-role",
        command,
        outcome: "rejected:source-role-mismatch",
    })
}

fn missing_authority() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.authority.can_persist = false;
    super::render::rejection_row(super::render::RejectionInput {
        id: "missing-authority",
        command,
        outcome: "rejected:authority-denied",
    })
}

fn expired_authority() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.authority.valid_until = 110;
    super::render::rejection_row(super::render::RejectionInput {
        id: "expired-authority",
        command,
        outcome: "rejected:authority-expired",
    })
}

fn stale_input() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.time.captured_at = Some(-2_000);
    super::render::rejection_row(super::render::RejectionInput {
        id: "stale-input",
        command,
        outcome: "rejected:invalid-time",
    })
}

fn duplicate_content() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    let mut prior = super::sample::prior(&command);
    prior.idempotency_identity = super::sample::identity(91);
    command.prior_admissions.push(prior);
    super::render::rejection_row(super::render::RejectionInput {
        id: "duplicate-content",
        command,
        outcome: "rejected:duplicate-content",
    })
}

fn conflicting_replay() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    let mut prior = super::sample::prior(&command);
    prior.content_identity = super::sample::identity(92);
    command.prior_admissions.push(prior);
    super::render::rejection_row(super::render::RejectionInput {
        id: "conflicting-replay",
        command,
        outcome: "rejected:conflicting-replay",
    })
}

fn exact_replay() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    let prior = super::sample::prior(&command);
    command.prior_admissions.push(prior);
    super::render::execute_row(super::render::ExecuteInput {
        id: "exact-replay",
        command,
        final_admission: super::sample::identity(1),
        final_content: super::sample::identity(3),
        expected: super::render::Expected {
            outcome: "replay:accepted",
            atomic_calls: 0,
            quarantine_calls: 0,
            redaction_calls: 0,
        },
    })
}

fn redacted_secret() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.sensitivity =
        neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: super::sample::identity(79),
        };
    super::render::execute_row(super::render::ExecuteInput {
        id: "secret-redacted-published",
        command,
        final_admission: super::sample::identity(81),
        final_content: super::sample::identity(82),
        expected: super::render::Expected {
            outcome: "redacted-and-published",
            atomic_calls: 1,
            quarantine_calls: 1,
            redaction_calls: 1,
        },
    })
}

fn restricted_quarantine() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    super::render::execute_row(super::render::ExecuteInput {
        id: "restricted-quarantined",
        command,
        final_admission: super::sample::identity(1),
        final_content: super::sample::identity(3),
        expected: super::render::Expected {
            outcome: "quarantined",
            atomic_calls: 0,
            quarantine_calls: 1,
            redaction_calls: 0,
        },
    })
}

fn stale_parent() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut command = super::sample::command()?;
    command.repository_parent = super::sample::epoch(99);
    let mut host = super::adapter::CampaignHost::new()?;
    let result = super::super::flow::execute(
        &mut host,
        super::sample::request(
            command,
            super::sample::identity(1),
            super::sample::identity(3),
        ),
    );
    let is_passed = matches!(
        result,
        Err(super::super::issue::OperationFailure::Repository(
            crate::commit::ExecutionFailure::Domain(
                neural_stream_memory_ir_store_core::store::TransitionError::StaleParent
            )
        ))
    ) && host.atomic_calls == 0;
    debug_assert_eq!(host.atomic_calls, 0);
    debug_assert!(host.admission_receipts.is_empty());
    Ok(super::render::failed_row(super::render::FailedInput {
        id: "stale-parent",
        outcome: "repository:stale-parent",
        adapter: &host,
        is_passed,
    }))
}

fn adapter_error() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut envelope = super::sample::envelope()?;
    envelope.role = "unsupported".to_string();
    let is_passed = matches!(
        super::super::adapter::map_inbound(envelope, super::sample::context()),
        Err(super::super::adapter::InboundError::UnsupportedRole)
    );
    Ok(super::render::adapter_row(super::render::AdapterInput {
        id: "adapter-error",
        outcome: "adapter:unsupported-role",
        is_passed,
    }))
}

fn malformed_envelope() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut envelope = super::sample::envelope()?;
    envelope.artifact_id.clear();
    let is_passed = matches!(
        super::super::adapter::map_inbound(envelope, super::sample::context()),
        Err(super::super::adapter::InboundError::MalformedArtifactIdentity)
    );
    Ok(super::render::adapter_row(super::render::AdapterInput {
        id: "malformed-envelope",
        outcome: "adapter:malformed-artifact-identity",
        is_passed,
    }))
}
