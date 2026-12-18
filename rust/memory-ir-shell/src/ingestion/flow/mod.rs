mod input;

pub use input::AdmissionRequest;

/// Observed result of one application admission operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdmissionOutcome {
    /// Exact prior outcome returned without another protected effect.
    Replay(neural_stream_memory_ir_core::admission::Replayed),
    /// New shell observations were recorded in this receipt.
    Observed(Box<super::evidence::AdmissionReceipt>),
}

/// Decide, protect, persist, and record one mapped evidence command.
pub fn execute<Host>(
    host: &mut Host,
    request: AdmissionRequest,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::QuarantinePort
        + super::ports::RedactionPort
        + super::ports::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    if request.command.role
        == neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
        && request.canonical.as_ref().is_none_or(|write| {
            write.artifact_id != request.command.artifact_id
                || write.content_identity != request.command.content_identity
                || Some(write.manifest_identity) != request.command.payload.attachment_identity()
                || write.manifest_identity != request.command.provenance_identity
                || write.role != request.command.role
                || write.source_role != request.command.source.role
                || write.admission_identity != request.command.admission_identity
        })
    {
        return Err(super::issue::OperationFailure::DerivedSummaryMissingLineage);
    }
    let decision =
        neural_stream_memory_ir_core::admission::decide(request.command.clone(), request.policy);
    debug_assert!(match &decision {
        neural_stream_memory_ir_core::admission::Decision::Accept(plan) => {
            !plan.events.is_empty()
        }
        neural_stream_memory_ir_core::admission::Decision::Reject(value) => {
            matches!(
                value.event,
                neural_stream_memory_ir_core::admission::Event::Rejected(_)
            )
        }
        neural_stream_memory_ir_core::admission::Decision::Quarantine(value) => {
            value.event == neural_stream_memory_ir_core::admission::Event::Quarantined
        }
        neural_stream_memory_ir_core::admission::Decision::Replay(value) => {
            value.event == neural_stream_memory_ir_core::admission::Event::Replayed
        }
    });
    debug_assert!(!request.command.artifact_id.as_str().is_empty());
    match decision {
        neural_stream_memory_ir_core::admission::Decision::Replay(replay) => {
            Ok(AdmissionOutcome::Replay(replay))
        }
        neural_stream_memory_ir_core::admission::Decision::Reject(rejected) => {
            record_rejection(host, &request, rejected, None, None)
        }
        neural_stream_memory_ir_core::admission::Decision::Accept(plan) => {
            persist_and_record(host, &request, &plan, None, None)
        }
        neural_stream_memory_ir_core::admission::Decision::Quarantine(plan) => {
            protect(host, request, &plan)
        }
    }
}

fn protect<Host>(
    host: &mut Host,
    request: AdmissionRequest,
    plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::QuarantinePort
        + super::ports::RedactionPort
        + super::ports::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let quarantine = host.quarantine(plan)?;
    // The quarantine port has run, and only an admission receipt lets a retry
    // recognise this request, so each refusal from here on records one first.
    // A refused observation is not named in it; an exposure it reported is.
    if let Err(refusal) = validate_quarantine(plan, &quarantine) {
        let recorded = record_quarantine(host, &request, None, None, quarantine.retrieval_exposed);
        return Err(after_record(recorded, refusal));
    }
    if plan.action == neural_stream_memory_ir_core::admission::QuarantineAction::QuarantineOnly {
        return record_quarantine(host, &request, Some(&quarantine), None, false);
    }
    let redaction = match host.redact(&request.command, &quarantine) {
        Ok(redaction) => redaction,
        Err(failure) => {
            let recorded = record_quarantine(host, &request, Some(&quarantine), None, false);
            return Err(after_record(recorded, failure));
        }
    };
    if let Err(refusal) = validate_redaction(&request.command, &redaction) {
        let exposed = redaction.raw_retrieval_exposed;
        let recorded = record_quarantine(host, &request, Some(&quarantine), None, exposed);
        return Err(after_record(recorded, refusal));
    }
    readmit_redacted(host, request, &quarantine, &redaction)
}

fn readmit_redacted<Host>(
    host: &mut Host,
    request: AdmissionRequest,
    quarantine: &super::ports::QuarantineObservation,
    redaction: &super::ports::RedactionObservation,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let _redaction_observation = Vec::from([redaction.redaction_identity]);
    let mut replacement = request.command.clone();
    replacement.admission_identity = redaction.redacted_admission_identity;
    replacement.idempotency_identity = redaction.redacted_idempotency_identity;
    replacement.content_identity = redaction.redacted_content_identity;
    replacement.payload = redaction.redacted_payload.clone();
    replacement.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Redacted {
        source_content_identity: redaction.source_content_identity,
        redaction_identity: redaction.redaction_identity,
        information_loss: redaction.information_loss,
    };
    debug_assert_ne!(
        replacement.content_identity,
        request.command.content_identity
    );
    debug_assert!(redaction.information_loss);
    let decision = neural_stream_memory_ir_core::admission::decide(replacement, request.policy);
    match decision {
        neural_stream_memory_ir_core::admission::Decision::Accept(plan) => {
            persist_and_record(host, &request, &plan, Some(quarantine), Some(redaction))
        }
        neural_stream_memory_ir_core::admission::Decision::Reject(rejected) => {
            record_rejection(host, &request, rejected, Some(quarantine), Some(redaction))
        }
        neural_stream_memory_ir_core::admission::Decision::Quarantine(_) => {
            record_quarantine(host, &request, Some(quarantine), Some(redaction), false)
        }
        neural_stream_memory_ir_core::admission::Decision::Replay(_) => {
            let recorded =
                record_quarantine(host, &request, Some(quarantine), Some(redaction), false);
            Err(after_record(
                recorded,
                super::issue::OperationFailure::RedactionReadmission,
            ))
        }
    }
}

fn persist_and_record<Host>(
    host: &mut Host,
    request: &AdmissionRequest,
    plan: &neural_stream_memory_ir_core::admission::EvidencePersistencePlan,
    quarantine: Option<&super::ports::QuarantineObservation>,
    redaction: Option<&super::ports::RedactionObservation>,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let outcome = match super::repository::persist(
        host,
        plan,
        request.repository,
        request.canonical.as_ref(),
    ) {
        Ok(outcome) => outcome,
        Err(super::issue::OperationFailure::Repository(
            crate::commit::ExecutionFailure::ReceiptUnrecorded(repository),
        )) => {
            // The repository effects happened and their receipt is not
            // recorded. The admission receipt links it, so build it here and
            // return both, rather than record the link before what it names.
            let admission = super::evidence::build_receipt(accepted_facts(
                request,
                super::evidence::receipt_status(&repository, redaction.is_some()),
                quarantine,
                redaction,
                Some(&repository),
            ))?;
            return Err(super::issue::OperationFailure::ReceiptUnrecorded {
                admission: Box::new(admission),
                repository: Some(repository),
            });
        }
        Err(error) => {
            // Quarantine, and redaction when present, already happened, and
            // the admission receipt is their only record: record them before
            // returning the repository failure.
            if let Some(quarantine) = quarantine {
                return Err(record_protection(
                    host, request, quarantine, redaction, error,
                ));
            }
            return Err(error);
        }
    };
    let (status, repository) = super::evidence::repository_status(&outcome, redaction.is_some());
    let mut facts = accepted_facts(request, status, quarantine, redaction, repository);
    facts.unlinked_transaction = super::evidence::replayed_transaction(&outcome);
    record(host, facts)
}

/// Record the quarantine and redaction behind a repository failure and
/// return that failure. A refusal before any repository effect leaves the
/// replacement unpublished, so the input is recorded as quarantined. Once
/// the replacement may have been committed or published, the receipt says
/// only that publication was not observed (accepted, not persisted) and
/// binds the requested repository transaction, since no repository receipt
/// links it. If the receipt cannot be recorded, it is returned with the
/// failure.
fn record_protection<Host>(
    host: &mut Host,
    request: &AdmissionRequest,
    quarantine: &super::ports::QuarantineObservation,
    redaction: Option<&super::ports::RedactionObservation>,
    failure: super::issue::OperationFailure,
) -> super::issue::OperationFailure
where
    Host: super::ports::AdmissionReceiptPort,
{
    let is_before_repository_effect = matches!(
        failure,
        super::issue::OperationFailure::ObservationMismatch
            | super::issue::OperationFailure::Repository(
                crate::commit::ExecutionFailure::Domain(_)
                    | crate::commit::ExecutionFailure::LoadState
            )
    );
    let recorded = if is_before_repository_effect {
        record_quarantine(host, request, Some(quarantine), redaction, false)
    } else {
        let mut facts = accepted_facts(
            request,
            super::evidence::AdmissionStatus::AcceptedNotPersisted,
            Some(quarantine),
            redaction,
            None,
        );
        facts.unlinked_transaction = Some(request.repository.transaction_identity);
        record(host, facts)
    };
    after_record(recorded, failure)
}

/// Return `failure` once `recorded` holds the receipt of the effects before
/// it; a receipt that could not be recorded is returned with `failure`.
fn after_record(
    recorded: Result<AdmissionOutcome, super::issue::OperationFailure>,
    failure: super::issue::OperationFailure,
) -> super::issue::OperationFailure {
    match recorded {
        Ok(_) => failure,
        Err(super::issue::OperationFailure::ReceiptUnrecorded { admission, .. }) => {
            super::issue::OperationFailure::RepositoryFailureUnrecorded {
                admission,
                failure: Box::new(failure),
            }
        }
        Err(error) => error,
    }
}

fn accepted_facts<'a>(
    request: &'a AdmissionRequest,
    status: super::evidence::AdmissionStatus,
    quarantine: Option<&'a super::ports::QuarantineObservation>,
    redaction: Option<&'a super::ports::RedactionObservation>,
    repository: Option<&'a crate::commit::RepositoryReceipt>,
) -> super::evidence::ReceiptFacts<'a> {
    super::evidence::ReceiptFacts {
        command: &request.command,
        inbound_adapter: request.inbound_adapter.as_str(),
        status,
        decision: "accept",
        rejection: None,
        quarantine,
        redaction,
        refused_exposure: false,
        repository,
        unlinked_transaction: None,
    }
}

fn record_rejection<Host>(
    host: &mut Host,
    request: &AdmissionRequest,
    rejected: neural_stream_memory_ir_core::admission::RejectedEvidence,
    quarantine: Option<&super::ports::QuarantineObservation>,
    redaction: Option<&super::ports::RedactionObservation>,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::AdmissionReceiptPort,
{
    record(
        host,
        super::evidence::ReceiptFacts {
            command: &request.command,
            inbound_adapter: request.inbound_adapter.as_str(),
            status: super::evidence::AdmissionStatus::Rejected,
            decision: "reject",
            rejection: Some(rejected.reason),
            quarantine,
            redaction,
            refused_exposure: false,
            repository: None,
            unlinked_transaction: None,
        },
    )
}

/// Record the input as quarantined and unpublished, naming only the
/// `quarantine` and `redaction` observations that passed validation. A
/// refused quarantine observation is passed as `None`, so the receipt claims
/// no stored quarantine; `refused_exposure` keeps a raw exposure that a
/// refused observation reported.
fn record_quarantine<Host>(
    host: &mut Host,
    request: &AdmissionRequest,
    quarantine: Option<&super::ports::QuarantineObservation>,
    redaction: Option<&super::ports::RedactionObservation>,
    refused_exposure: bool,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::AdmissionReceiptPort,
{
    record(
        host,
        super::evidence::ReceiptFacts {
            command: &request.command,
            inbound_adapter: request.inbound_adapter.as_str(),
            status: super::evidence::AdmissionStatus::Quarantined,
            decision: "quarantine",
            rejection: None,
            quarantine,
            redaction,
            refused_exposure,
            repository: None,
            unlinked_transaction: None,
        },
    )
}

fn record<Host>(
    host: &mut Host,
    facts: super::evidence::ReceiptFacts<'_>,
) -> Result<AdmissionOutcome, super::issue::OperationFailure>
where
    Host: super::ports::AdmissionReceiptPort,
{
    let receipt = super::evidence::build_receipt(facts)?;
    // The effects this receipt records already happened, and only it lets a
    // retry recognise them: a failed write hands it back for recording.
    match host.record_admission_receipt(&receipt) {
        Ok(()) => Ok(AdmissionOutcome::Observed(Box::new(receipt))),
        Err(_unrecorded) => Err(super::issue::OperationFailure::ReceiptUnrecorded {
            admission: Box::new(receipt),
            repository: None,
        }),
    }
}

fn validate_quarantine(
    plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    observation: &super::ports::QuarantineObservation,
) -> Result<(), super::issue::OperationFailure> {
    let _adapter_observation = Vec::from([observation.quarantine_identity]);
    let is_bound = observation.admission_identity == plan.admission_identity
        && observation.content_identity == plan.content_identity;
    // The absent digest names no quarantine record and an empty identity no
    // adapter: such an observation records no quarantine.
    let is_identified = observation.quarantine_identity.digest_bytes() != [0; 32]
        && !observation.adapter_identity.is_empty();
    if !is_bound || !is_identified || !observation.stored || observation.retrieval_exposed {
        return Err(super::issue::OperationFailure::ObservationMismatch);
    }
    debug_assert!(observation.stored);
    debug_assert!(!observation.retrieval_exposed);
    Ok(())
}

fn validate_redaction(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    observation: &super::ports::RedactionObservation,
) -> Result<(), super::issue::OperationFailure> {
    let _adapter_observation = Vec::from([observation.redaction_identity]);
    let is_bound = observation.source_content_identity == command.content_identity
        && observation.redacted_content_identity != command.content_identity
        && observation.adapter_identity == super::ports::VALENCE_REDACTION_ADAPTER;
    // The absent digest names no redaction and no replacement to re-admit.
    let is_identified = [
        observation.redaction_identity,
        observation.redacted_admission_identity,
        observation.redacted_idempotency_identity,
        observation.redacted_content_identity,
    ]
    .iter()
    .all(|identity| identity.digest_bytes() != [0; 32]);
    if !is_bound
        || !is_identified
        || !observation.information_loss
        || observation.raw_retrieval_exposed
    {
        return Err(super::issue::OperationFailure::ObservationMismatch);
    }
    debug_assert!(observation.information_loss);
    debug_assert!(!observation.raw_retrieval_exposed);
    Ok(())
}
