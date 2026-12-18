pub(super) struct Expected {
    pub(super) outcome: &'static str,
    pub(super) atomic_calls: u32,
    pub(super) quarantine_calls: u32,
    pub(super) redaction_calls: u32,
}

pub(super) struct ExecuteInput {
    pub(super) id: &'static str,
    pub(super) command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    pub(super) final_admission: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) final_content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) expected: Expected,
}

pub(super) struct RejectionInput {
    pub(super) id: &'static str,
    pub(super) command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    pub(super) outcome: &'static str,
}

pub(super) struct AdapterInput {
    pub(super) id: &'static str,
    pub(super) outcome: &'static str,
    pub(super) is_passed: bool,
}

pub(super) struct FailedInput<'a> {
    pub(super) id: &'static str,
    pub(super) outcome: &'static str,
    pub(super) adapter: &'a super::adapter::CampaignHost,
    pub(super) is_passed: bool,
}

pub(super) fn rejection_row(
    input: RejectionInput,
) -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    execute_row(ExecuteInput {
        id: input.id,
        command: input.command,
        final_admission: super::sample::identity(1),
        final_content: super::sample::identity(3),
        expected: Expected {
            outcome: input.outcome,
            atomic_calls: 0,
            quarantine_calls: 0,
            redaction_calls: 0,
        },
    })
}

pub(super) fn execute_row(
    input: ExecuteInput,
) -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut host = super::adapter::CampaignHost::new()?;
    let result = super::super::flow::execute(
        &mut host,
        super::sample::request(input.command, input.final_admission, input.final_content),
    )?;
    let (outcome, is_persisted, is_exposed, receipt_blake3) = describe(result);
    let is_passed = outcome == input.expected.outcome
        && host.atomic_calls == input.expected.atomic_calls
        && host.quarantine_calls == input.expected.quarantine_calls
        && host.redaction_calls == input.expected.redaction_calls
        && !is_exposed;
    debug_assert_eq!(host.atomic_calls, input.expected.atomic_calls);
    debug_assert!(!is_exposed);
    Ok(super::model::CaseRow {
        id: input.id,
        outcome,
        persisted: is_persisted,
        atomic_calls: host.atomic_calls,
        quarantine_calls: host.quarantine_calls,
        redaction_calls: host.redaction_calls,
        raw_retrieval_exposed: is_exposed,
        receipt_blake3,
        passed: is_passed,
    })
}

fn describe(result: super::super::flow::AdmissionOutcome) -> (String, bool, bool, Option<String>) {
    if let super::super::flow::AdmissionOutcome::Replay(value) = &result {
        let label = match value.outcome {
            neural_stream_memory_ir_core::admission::PriorOutcome::Accepted => "replay:accepted",
            neural_stream_memory_ir_core::admission::PriorOutcome::Rejected => "replay:rejected",
            neural_stream_memory_ir_core::admission::PriorOutcome::Quarantined => {
                "replay:quarantined"
            }
        };
        debug_assert!(!label.is_empty());
        debug_assert_eq!(
            value.event,
            neural_stream_memory_ir_core::admission::Event::Replayed
        );
        return (label.to_string(), false, false, None);
    }
    let super::super::flow::AdmissionOutcome::Observed(receipt) = result else {
        return ("unsupported-outcome".to_string(), false, false, None);
    };
    let status = if let Some(reason) = receipt.rejection {
        format!("rejected:{reason}")
    } else {
        status_label(receipt.status).to_string()
    };
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.truth_verified);
    (
        status,
        receipt.persisted,
        receipt.raw_retrieval_exposed,
        Some(receipt.receipt_blake3.clone()),
    )
}

const fn status_label(status: super::super::evidence::AdmissionStatus) -> &'static str {
    if matches!(status, super::super::evidence::AdmissionStatus::Rejected) {
        "rejected"
    } else if matches!(status, super::super::evidence::AdmissionStatus::Quarantined) {
        "quarantined"
    } else if matches!(
        status,
        super::super::evidence::AdmissionStatus::RedactedAndPublished
    ) {
        "redacted-and-published"
    } else if matches!(status, super::super::evidence::AdmissionStatus::Published) {
        "published"
    } else {
        "accepted-not-persisted"
    }
}

pub(super) fn failed_row(input: FailedInput<'_>) -> super::model::CaseRow {
    super::model::CaseRow {
        id: input.id,
        outcome: input.outcome.to_string(),
        persisted: false,
        atomic_calls: input.adapter.atomic_calls,
        quarantine_calls: input.adapter.quarantine_calls,
        redaction_calls: input.adapter.redaction_calls,
        raw_retrieval_exposed: false,
        receipt_blake3: None,
        passed: input.is_passed,
    }
}

pub(super) fn adapter_row(input: AdapterInput) -> super::model::CaseRow {
    super::model::CaseRow {
        id: input.id,
        outcome: input.outcome.to_string(),
        persisted: false,
        atomic_calls: 0,
        quarantine_calls: 0,
        redaction_calls: 0,
        raw_retrieval_exposed: false,
        receipt_blake3: None,
        passed: input.is_passed,
    }
}
