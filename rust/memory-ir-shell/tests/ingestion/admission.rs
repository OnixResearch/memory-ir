mod support;

fn request(
    command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    final_admission: neural_stream_memory_ir_contracts_core::ContentIdentity,
    final_content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_shell::ingestion::AdmissionRequest {
    neural_stream_memory_ir_shell::ingestion::AdmissionRequest::new(
        command,
        support::admission_policy(),
        support::write_context(final_admission, final_content),
        neural_stream_memory_ir_shell::ingestion::KAMACITE_SOURCE_ADAPTER.to_string(),
    )
}

fn prior(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
) -> neural_stream_memory_ir_core::admission::PriorFacts {
    neural_stream_memory_ir_core::admission::PriorFacts {
        admission_identity: command.admission_identity,
        idempotency_identity: command.idempotency_identity,
        artifact_id: command.artifact_id.clone(),
        role: command.role,
        content_identity: command.content_identity,
        source_identity: command.source.source_identity,
        provenance_identity: command.provenance_identity,
        temporal_identity: command.time.temporal_identity,
        receipt_identity: support::identity(90),
        outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
    }
}

#[test]
fn inbound_adapter_preserves_roles_and_malformed_errors() -> support::TestResult {
    let command = support::mapped_command()?;
    let mut wrong_schema = support::envelope()?;
    wrong_schema.schema = "http.request.v1".to_string();
    let mut wrong_role = support::envelope()?;
    wrong_role.role = "model-guessed-observation".to_string();
    assert_eq!(
        command.role,
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution
    );
    assert_eq!(
        command.source.role,
        neural_stream_memory_ir_core::admission::SourceRole::Executor
    );
    assert_eq!(
        neural_stream_memory_ir_shell::ingestion::map_inbound(
            wrong_schema,
            support::admission_context(),
        ),
        Err(neural_stream_memory_ir_shell::ingestion::InboundError::UnsupportedSchema)
    );
    assert_eq!(
        neural_stream_memory_ir_shell::ingestion::map_inbound(
            wrong_role,
            support::admission_context(),
        ),
        Err(neural_stream_memory_ir_shell::ingestion::InboundError::UnsupportedRole)
    );
    Ok(())
}

// Pins the closed errors for unreviewed decoder and source-role identities.
#[test]
fn inbound_adapter_reports_unsupported_adapter_and_source_role() -> support::TestResult {
    let mut wrong_adapter = support::envelope()?;
    wrong_adapter.adapter_identity = "unreviewed.adapter.v1".to_string();
    let mut wrong_source_role = support::envelope()?;
    wrong_source_role.source_role = "unreviewed-source".to_string();
    assert_eq!(
        neural_stream_memory_ir_shell::ingestion::map_inbound(
            wrong_adapter,
            support::admission_context(),
        ),
        Err(neural_stream_memory_ir_shell::ingestion::InboundError::UnsupportedAdapter)
    );
    assert_eq!(
        neural_stream_memory_ir_shell::ingestion::map_inbound(
            wrong_source_role,
            support::admission_context(),
        ),
        Err(neural_stream_memory_ir_shell::ingestion::InboundError::UnsupportedSourceRole)
    );
    Ok(())
}

#[test]
fn accepted_input_uses_one_atomic_repository_transaction() -> support::TestResult {
    let command = support::mapped_command()?;
    let mut host = support::TestHost::new()?;
    let outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(1), support::identity(3)),
    )
    .map_err(|_error| "valid admission must execute")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("new admission must return an observed receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published
    );
    assert!(receipt.persisted);
    assert!(!receipt.truth_verified);
    assert_eq!(host.atomic_calls, 1);
    assert_eq!(host.repository_receipts.len(), 1);
    assert_eq!(host.admission_receipts.len(), 1);
    Ok(())
}

#[test]
fn secret_is_quarantined_redacted_readmitted_and_published() -> support::TestResult {
    let mut envelope = support::envelope()?;
    envelope.sensitivity =
        neural_stream_memory_ir_shell::ingestion::DecodedSensitivity::SecretDetected {
            detector_digest: [79; 32],
        };
    let command = neural_stream_memory_ir_shell::ingestion::map_inbound(
        envelope,
        support::admission_context(),
    )
    .map_err(|_error| "secret envelope must map")?;
    let mut host = support::TestHost::new()?;
    let outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    )
    .map_err(|_error| "bounded redaction must execute")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("redacted admission must return a receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::RedactedAndPublished
    );
    assert_eq!(host.quarantine_calls, 1);
    assert_eq!(host.redaction_calls, 1);
    assert_eq!(host.atomic_calls, 1);
    assert!(receipt.information_loss);
    assert!(receipt.quarantine_stored);
    assert!(!receipt.raw_retrieval_exposed);
    assert!(receipt.persisted);
    assert_eq!(
        host.state
            .artifacts
            .last()
            .map(|value| value.content_identity),
        Some(support::identity(82))
    );
    Ok(())
}

fn observed_receipt(
    result: Result<
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    >,
) -> Result<neural_stream_memory_ir_shell::ingestion::AdmissionReceipt, &'static str> {
    if let Ok(neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt)) =
        result
    {
        Ok(*receipt)
    } else {
        Err("the admission must return an observed receipt")
    }
}

// Pins that an input admitted already redacted stays published and binds
// the redaction it declares, which the core checked, as does its
// quarantine when the policy refuses redacted input; a public input binds
// none, and a rejected input none of its unchecked facts.
#[test]
fn already_redacted_input_binds_its_declared_redaction() -> support::TestResult {
    let mut envelope = support::envelope()?;
    envelope.sensitivity = neural_stream_memory_ir_shell::ingestion::DecodedSensitivity::Redacted {
        source_content_digest: [9; 32],
        redaction_digest: [10; 32],
        information_loss: true,
    };
    let redacted = neural_stream_memory_ir_shell::ingestion::map_inbound(
        envelope,
        support::admission_context(),
    )
    .map_err(|_error| "a redacted envelope must map")?;
    let mut denied = redacted.clone();
    denied.authority.can_persist = false;
    let mut disallowed = request(redacted.clone(), support::identity(1), support::identity(3));
    disallowed.policy.allow_redacted = false;
    let cases = [
        (
            request(redacted, support::identity(1), support::identity(3)),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
            Some(hex(10)),
            (0, 1),
        ),
        (
            disallowed,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
            Some(hex(10)),
            (1, 0),
        ),
        (
            request(denied, support::identity(1), support::identity(3)),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected,
            None,
            (0, 0),
        ),
        (
            request(
                support::mapped_command()?,
                support::identity(1),
                support::identity(3),
            ),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
            None,
            (0, 1),
        ),
    ];
    for (admission, status, redaction, (quarantines, commits)) in cases {
        let mut host = support::TestHost::new()?;
        let receipt = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
            &mut host, admission,
        ))?;
        let is_bound = redaction.is_some();
        assert_eq!(
            (
                receipt.status,
                receipt.redaction_blake3,
                receipt.information_loss,
                receipt.redaction_adapter
            ),
            (status, redaction, is_bound, None)
        );
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            (quarantines, 0, commits)
        );
    }
    Ok(())
}

// Pins that a redacted publication binds the replacement the core
// re-admitted and the content it published, so two replacements give two
// receipts; a rejected replacement is named the same way, and a receipt
// without redaction keeps its bytes (neither key is serialized).
#[test]
fn redacted_publication_binds_the_readmitted_replacement() -> support::TestResult {
    let mut receipts = Vec::new();
    for (content, text) in [(82, "[credential redacted]"), (85, "[other replacement]")] {
        let command = secret_command()?;
        let mut redaction = valid_redaction(
            &command,
            support::payload(
                neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
                text,
            )?,
        );
        redaction.redacted_content_identity = support::identity(content);
        let mut host = support::TestHost::new()?;
        host.redaction_override = Some(redaction);
        let receipt = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(command, support::identity(81), support::identity(content)),
        ))?;
        assert_eq!(
            (
                receipt.status,
                receipt.readmitted_admission_blake3,
                receipt.redacted_content_blake3
            ),
            (
                neural_stream_memory_ir_shell::ingestion::AdmissionStatus::RedactedAndPublished,
                Some(hex(81)),
                Some(hex(content))
            )
        );
        assert_eq!(
            host.state
                .artifacts
                .last()
                .map(|artifact| artifact.content_identity),
            Some(support::identity(content))
        );
        receipts.push(receipt.receipt_blake3);
    }
    assert_ne!(receipts[0], receipts[1]);
    let command = secret_command()?;
    let mut host = support::TestHost::new()?;
    host.redaction_override = Some(valid_redaction(
        &command,
        support::payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion,
            "redacted but wrong role",
        )?,
    ));
    let rejected = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    ))?;
    assert_eq!(
        (
            rejected.rejection,
            rejected.readmitted_admission_blake3,
            rejected.redacted_content_blake3
        ),
        (Some("payload-role-mismatch"), Some(hex(81)), Some(hex(82)))
    );
    let mut host = support::TestHost::new()?;
    let public = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            support::mapped_command()?,
            support::identity(1),
            support::identity(3),
        ),
    ))?;
    let bytes = serde_json::to_value(&public).map_err(|_error| "a receipt must serialize")?;
    assert_eq!(
        (
            bytes.get("readmitted_admission_blake3"),
            bytes.get("redacted_content_blake3")
        ),
        (None, None)
    );
    Ok(())
}

#[test]
fn missing_authority_and_restricted_input_never_reach_repository() -> support::TestResult {
    let mut denied = support::mapped_command()?;
    denied.authority.can_persist = false;
    let mut restricted = support::mapped_command()?;
    restricted.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    let mut denied_host = support::TestHost::new()?;
    let denied_outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut denied_host,
        request(denied, support::identity(1), support::identity(3)),
    )
    .map_err(|_error| "denial receipt must record")?;
    let mut restricted_host = support::TestHost::new()?;
    let restricted_outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut restricted_host,
        request(restricted, support::identity(1), support::identity(3)),
    )
    .map_err(|_error| "quarantine receipt must record")?;
    assert!(matches!(
        denied_outcome,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(ref receipt)
            if receipt.status == neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected
    ));
    assert!(matches!(
        restricted_outcome,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(ref receipt)
            if receipt.status == neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined
    ));
    assert_eq!(denied_host.atomic_calls, 0);
    assert_eq!(restricted_host.atomic_calls, 0);
    assert_eq!(restricted_host.quarantine_calls, 1);
    Ok(())
}

#[test]
fn exact_replay_and_stale_parent_make_no_new_commit() -> support::TestResult {
    let mut replay = support::mapped_command()?;
    let prior = prior(&replay);
    replay.prior_admissions.push(prior);
    let mut replay_host = support::TestHost::new()?;
    let replay_outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut replay_host,
        request(replay, support::identity(1), support::identity(3)),
    )
    .map_err(|_error| "exact replay must return")?;
    let mut stale = support::mapped_command()?;
    stale.repository_parent = support::epoch(99);
    let mut stale_host = support::TestHost::new()?;
    let stale_outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut stale_host,
        request(stale, support::identity(1), support::identity(3)),
    );
    assert!(matches!(
        replay_outcome,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Replay(_)
    ));
    assert_eq!(replay_host.atomic_calls, 0);
    assert!(matches!(
        stale_outcome,
        Err(
            neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
                neural_stream_memory_ir_shell::commit::ExecutionFailure::Domain(
                    neural_stream_memory_ir_store_core::store::TransitionError::StaleParent
                )
            )
        )
    ));
    assert_eq!(stale_host.atomic_calls, 0);
    Ok(())
}

#[test]
fn raw_exposure_observation_fails_before_redaction_and_persistence() -> support::TestResult {
    let mut command = support::mapped_command()?;
    command.sensitivity =
        neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: support::identity(79),
        };
    let mut host = support::TestHost::new()?;
    host.expose_raw = true;
    let outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    );
    assert!(matches!(
        outcome,
        Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
    ));
    assert_eq!(host.quarantine_calls, 1);
    assert_eq!(host.redaction_calls, 0);
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

fn secret_command()
-> Result<neural_stream_memory_ir_core::admission::AdmitEvidenceCommand, &'static str> {
    let mut command = support::mapped_command()?;
    command.sensitivity =
        neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: support::identity(79),
        };
    Ok(command)
}

fn valid_quarantine(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
) -> neural_stream_memory_ir_shell::ingestion::QuarantineObservation {
    neural_stream_memory_ir_shell::ingestion::QuarantineObservation {
        admission_identity: command.admission_identity,
        content_identity: command.content_identity,
        quarantine_identity: support::identity(80),
        adapter_identity: "fixture-quarantine.v1".to_string(),
        stored: true,
        retrieval_exposed: false,
    }
}

fn valid_redaction(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    payload: neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
) -> neural_stream_memory_ir_shell::ingestion::RedactionObservation {
    neural_stream_memory_ir_shell::ingestion::RedactionObservation {
        source_content_identity: command.content_identity,
        redacted_content_identity: support::identity(82),
        redacted_admission_identity: support::identity(81),
        redacted_idempotency_identity: support::identity(83),
        redaction_identity: support::identity(84),
        redacted_payload: payload,
        adapter_identity: neural_stream_memory_ir_shell::ingestion::VALENCE_REDACTION_ADAPTER
            .to_string(),
        information_loss: true,
        raw_retrieval_exposed: false,
    }
}

fn hex(byte: u8) -> String {
    blake3::Hash::from_bytes([byte; 32]).to_hex().to_string()
}

fn only_receipt(
    host: &support::TestHost,
) -> Result<&neural_stream_memory_ir_shell::ingestion::AdmissionReceipt, &'static str> {
    if let [receipt] = host.admission_receipts.as_slice() {
        Ok(receipt)
    } else {
        Err("the protective effects must have one admission receipt")
    }
}

/// Status, decision, publication, stored quarantine, quarantine record and
/// adapter, redaction identity, information loss and raw exposure, as one
/// admission receipt states them.
type ProtectionClaims = (
    neural_stream_memory_ir_shell::ingestion::AdmissionStatus,
    &'static str,
    bool,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    bool,
);

fn protection_claims(
    receipt: &neural_stream_memory_ir_shell::ingestion::AdmissionReceipt,
) -> ProtectionClaims {
    (
        receipt.status,
        receipt.decision,
        receipt.persisted,
        receipt.quarantine_stored,
        receipt.quarantine_blake3.clone(),
        receipt.quarantine_adapter.clone(),
        receipt.redaction_blake3.clone(),
        receipt.information_loss,
        receipt.raw_retrieval_exposed,
    )
}

/// Claims of a receipt recording a validated quarantine and nothing after it.
fn quarantine_only_claims(is_exposed: bool) -> ProtectionClaims {
    (
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
        "quarantine",
        false,
        true,
        Some(hex(80)),
        Some("fixture-quarantine.v1".to_string()),
        None,
        false,
        is_exposed,
    )
}

// Pins quarantine identity binding, storage, and retrieval isolation
// independently. The quarantine port has run, so each refusal records a
// quarantined receipt that names no stored quarantine, keeping any exposure
// the refused observation reported, and no other effect follows.
#[test]
fn quarantine_observation_rejects_each_unbound_or_unsafe_fact() -> support::TestResult {
    #[derive(Clone, Copy)]
    enum InvalidFact {
        Admission,
        Content,
        AbsentRecord,
        EmptyAdapter,
        NotStored,
        RetrievalExposed,
    }

    let mut restricted = support::mapped_command()?;
    restricted.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    let cases = [
        InvalidFact::Admission,
        InvalidFact::Content,
        InvalidFact::AbsentRecord,
        InvalidFact::EmptyAdapter,
        InvalidFact::NotStored,
        InvalidFact::RetrievalExposed,
    ]
    .into_iter()
    .flat_map(|fact| [(fact, true), (fact, false)]);
    for (invalid_fact, is_secret) in cases {
        let command = if is_secret {
            secret_command()?
        } else {
            restricted.clone()
        };
        let mut observation = valid_quarantine(&command);
        let is_exposed = matches!(invalid_fact, InvalidFact::RetrievalExposed);
        match invalid_fact {
            InvalidFact::Admission => observation.admission_identity = support::identity(81),
            InvalidFact::Content => observation.content_identity = support::identity(81),
            InvalidFact::AbsentRecord => observation.quarantine_identity = support::identity(0),
            InvalidFact::EmptyAdapter => observation.adapter_identity.clear(),
            InvalidFact::NotStored => observation.stored = false,
            InvalidFact::RetrievalExposed => observation.retrieval_exposed = true,
        }
        let mut host = support::TestHost::new()?;
        host.quarantine_override = Some(observation);
        let result = neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(command, support::identity(81), support::identity(82)),
        );
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
        ));
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            (1, 0, 0)
        );
        assert_eq!(
            protection_claims(only_receipt(&host)?),
            (
                neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
                "quarantine",
                false,
                false,
                None,
                None,
                None,
                false,
                is_exposed,
            )
        );
    }
    Ok(())
}

// Pins every redaction binding, refuses an observation naming the absent
// redaction, replacement admission, retry or content identity, and requires
// loss without exposing raw retrieval. Each refusal records the validated
// quarantine, not the refused redaction, keeping any exposure it reported.
#[test]
fn redaction_observation_rejects_each_unbound_or_unsafe_fact() -> support::TestResult {
    enum InvalidFact {
        Source,
        Replacement,
        Adapter,
        AbsentRedaction,
        AbsentAdmission,
        AbsentIdempotency,
        AbsentContent,
        NoInformationLoss,
        RawRetrievalExposed,
    }

    for invalid_fact in [
        InvalidFact::Source,
        InvalidFact::Replacement,
        InvalidFact::Adapter,
        InvalidFact::AbsentRedaction,
        InvalidFact::AbsentAdmission,
        InvalidFact::AbsentIdempotency,
        InvalidFact::AbsentContent,
        InvalidFact::NoInformationLoss,
        InvalidFact::RawRetrievalExposed,
    ] {
        let command = secret_command()?;
        let mut observation = valid_redaction(
            &command,
            support::payload(
                neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution,
                "[credential redacted]",
            )?,
        );
        let is_exposed = matches!(invalid_fact, InvalidFact::RawRetrievalExposed);
        match invalid_fact {
            InvalidFact::Source => observation.source_content_identity = support::identity(81),
            InvalidFact::Replacement => {
                observation.redacted_content_identity = command.content_identity;
            }
            InvalidFact::Adapter => {
                observation.adapter_identity = "unreviewed.redactor".to_string()
            }
            InvalidFact::AbsentRedaction => observation.redaction_identity = support::identity(0),
            InvalidFact::AbsentAdmission => {
                observation.redacted_admission_identity = support::identity(0);
            }
            InvalidFact::AbsentIdempotency => {
                observation.redacted_idempotency_identity = support::identity(0);
            }
            InvalidFact::AbsentContent => {
                observation.redacted_content_identity = support::identity(0);
            }
            InvalidFact::NoInformationLoss => observation.information_loss = false,
            InvalidFact::RawRetrievalExposed => observation.raw_retrieval_exposed = true,
        }
        let mut host = support::TestHost::new()?;
        host.redaction_override = Some(observation);
        let result = neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(command, support::identity(81), support::identity(82)),
        );
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
        ));
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            (1, 1, 0)
        );
        assert_eq!(
            protection_claims(only_receipt(&host)?),
            quarantine_only_claims(is_exposed)
        );
    }
    Ok(())
}

// Pins that a failed redaction adapter after a validated quarantine records
// that quarantine before its failure is returned.
#[test]
fn redaction_adapter_failure_records_the_quarantine() -> support::TestResult {
    let mut host = support::TestHost::new()?;
    host.fail_redaction = true;
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            secret_command()?,
            support::identity(81),
            support::identity(82),
        ),
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::RedactionAdapter)
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 0)
    );
    assert_eq!(
        protection_claims(only_receipt(&host)?),
        quarantine_only_claims(false)
    );
    Ok(())
}

// Pins replacement payload re-admission against the command's evidence role.
#[test]
fn redacted_payload_is_rechecked_against_the_original_role() -> support::TestResult {
    let command = secret_command()?;
    let mut host = support::TestHost::new()?;
    host.redaction_override = Some(valid_redaction(
        &command,
        support::payload(
            neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion,
            "redacted but wrong role",
        )?,
    ));
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    );
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) =
        result.map_err(|_error| "wrong-role redaction must produce a rejection receipt")?
    else {
        return Err("redacted payload must not replay");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected
    );
    assert_eq!(receipt.rejection, Some("payload-role-mismatch"));
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// Pins rejection of a redacted replay under the replacement retry identity,
// recorded with the quarantine and redaction that came before it.
#[test]
fn redaction_readmission_rejects_exact_replacement_replay() -> support::TestResult {
    let mut command = secret_command()?;
    let mut replacement_prior = prior(&command);
    replacement_prior.admission_identity = support::identity(81);
    replacement_prior.idempotency_identity = support::identity(83);
    replacement_prior.content_identity = support::identity(82);
    command.prior_admissions.push(replacement_prior);
    let mut host = support::TestHost::new()?;
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::RedactionReadmission)
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 0)
    );
    assert_eq!(
        protection_claims(only_receipt(&host)?),
        (
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
            "quarantine",
            false,
            true,
            Some(hex(80)),
            Some("fixture-quarantine.v1".to_string()),
            Some(hex(84)),
            true,
            false,
        )
    );
    Ok(())
}

// Pins that the receipt of a refused quarantine observation lets an exact
// retry replay, so the quarantine port runs once.
#[test]
fn refused_quarantine_observation_is_replayed_without_a_second_quarantine() -> support::TestResult {
    let command = secret_command()?;
    let mut observation = valid_quarantine(&command);
    observation.stored = false;
    let mut host = support::TestHost::new()?;
    host.quarantine_override = Some(observation);
    let first = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            command.clone(),
            support::identity(81),
            support::identity(82),
        ),
    );
    assert!(matches!(
        first,
        Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
    ));
    assert_eq!(
        only_receipt(&host)?.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined
    );
    let mut retry = command;
    let mut recorded = prior(&retry);
    recorded.outcome = neural_stream_memory_ir_core::admission::PriorOutcome::Quarantined;
    retry.prior_admissions.push(recorded);
    let replay = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(retry, support::identity(81), support::identity(82)),
    )
    .map_err(|_error| "the recorded refusal must replay")?;
    assert!(matches!(
        replay,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Replay(_)
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 0, 0)
    );
    assert_eq!(host.admission_receipts.len(), 1);
    Ok(())
}

// Pins that when the receipt of a refused quarantine observation cannot be
// recorded either, the refusal is returned with that receipt, and recording
// it repeats no effect.
#[test]
fn refused_observation_with_failed_receipt_returns_both() -> support::TestResult {
    let command = secret_command()?;
    let mut observation = valid_quarantine(&command);
    observation.stored = false;
    let mut host = support::TestHost::new()?;
    host.quarantine_override = Some(observation);
    host.fail_admission_receipt = true;
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    );
    let Err(
        neural_stream_memory_ir_shell::ingestion::OperationFailure::RepositoryFailureUnrecorded {
            admission,
            failure,
        },
    ) = result
    else {
        return Err("the refusal and the unrecorded receipt must both be returned");
    };
    assert!(matches!(
        *failure,
        neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch
    ));
    assert_eq!(
        (
            admission.status,
            admission.quarantine_stored,
            admission.quarantine_blake3.as_deref()
        ),
        (
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
            false,
            None
        )
    );
    assert!(host.admission_receipts.is_empty());
    host.fail_admission_receipt = false;
    record_admission(&mut host, &admission)?;
    assert_eq!(host.admission_receipts, [*admission]);
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 0, 0)
    );
    Ok(())
}

// Pins that a repository-level exact replay of a published redacted readmission still
// reports the redaction in its status.
#[test]
fn repository_replay_of_redacted_publication_keeps_redacted_status() -> support::TestResult {
    let command = secret_command()?;
    let mut host = support::TestHost::new()?;
    let parent = host.state.active_epoch.identity();
    host.state
        .prior_outcomes
        .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    support::identity(20),
                ),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    support::identity(83),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
                    support::identity(21),
                ),
            expected_parent: parent,
            transition_epoch: support::epoch(22),
            publication_epoch: support::epoch(22),
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        });
    let outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    )
    .map_err(|_error| "a replayed redacted readmission must execute")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("a repository replay must still record an admission receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::RedactedAndPublished
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// Pins that a failure after the redacted replacement may have been
// committed (here the atomic port committed, then failed) binds the
// requested repository transaction, which no repository receipt links, so
// two transactions give two receipts.
#[test]
fn failure_after_commit_binds_the_requested_transaction() -> support::TestResult {
    let mut receipts = Vec::new();
    for transaction in [20, 27] {
        let mut host = support::TestHost::new()?;
        host.post_commit_hook = Some(|_host| Err("the atomic port fails after committing"));
        let mut admission = request(
            secret_command()?,
            support::identity(81),
            support::identity(82),
        );
        admission.repository.transaction_identity =
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                support::identity(transaction),
            );
        let result = neural_stream_memory_ir_shell::ingestion::execute(&mut host, admission);
        assert!(matches!(
            result,
            Err(
                neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
                    neural_stream_memory_ir_shell::commit::ExecutionFailure::FixtureInput
                )
            )
        ));
        let receipt = only_receipt(&host)?;
        assert_eq!(
            (
                receipt.status,
                receipt.repository_receipt_blake3.clone(),
                receipt.repository_transaction_blake3.clone()
            ),
            (
                neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted,
                None,
                Some(hex(transaction))
            )
        );
        receipts.push(receipt.receipt_blake3.clone());
    }
    assert_ne!(receipts[0], receipts[1]);
    Ok(())
}

fn retained_outcome(
    host: &support::TestHost,
    transaction: u8,
    idempotency: u8,
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> neural_stream_memory_ir_store_core::store::PriorOutcome {
    neural_stream_memory_ir_store_core::store::PriorOutcome {
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                support::identity(transaction),
            ),
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                support::identity(idempotency),
            ),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            support::identity(21),
        ),
        expected_parent: host.state.active_epoch.identity(),
        transition_epoch: support::epoch(22),
        publication_epoch: support::epoch(22),
        phase,
    }
}

// Pins that an exact repository replay binds the replayed transaction, so
// replays of two transactions give two receipts, while a fresh commit links
// its repository receipt and serializes no transaction key.
#[test]
fn repository_replay_binds_the_replayed_transaction() -> support::TestResult {
    let mut receipts = Vec::new();
    for transaction in [20, 27] {
        let mut host = support::TestHost::new()?;
        let retained = retained_outcome(
            &host,
            transaction,
            2,
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        );
        host.state.prior_outcomes.push(retained);
        let mut admission = request(
            support::mapped_command()?,
            support::identity(1),
            support::identity(3),
        );
        admission.repository.transaction_identity =
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                support::identity(transaction),
            );
        let receipt = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
            &mut host, admission,
        ))?;
        assert_eq!(
            (
                receipt.status,
                receipt.repository_receipt_blake3,
                receipt.repository_transaction_blake3
            ),
            (
                neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
                None,
                Some(hex(transaction))
            )
        );
        assert_eq!(host.atomic_calls, 0);
        receipts.push(receipt.receipt_blake3);
    }
    assert_ne!(receipts[0], receipts[1]);
    let mut host = support::TestHost::new()?;
    let fresh = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            support::mapped_command()?,
            support::identity(1),
            support::identity(3),
        ),
    ))?;
    assert_eq!(
        fresh.repository_receipt_blake3,
        host.repository_receipts
            .first()
            .map(|receipt| receipt.receipt_blake3.clone())
    );
    let bytes = serde_json::to_value(&fresh).map_err(|_error| "a receipt must serialize")?;
    assert_eq!(bytes.get("repository_transaction_blake3"), None);
    Ok(())
}

// Pins that an exact repository replay of a commit whose publication was
// observed, or then acknowledged, is published, plain or redacted, while a
// replay of an uncertain publication is not.
#[test]
fn repository_replay_after_acknowledgement_is_published() -> support::TestResult {
    let cases = [
        (
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            false,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
        ),
        (
            neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged,
            false,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
        ),
        (
            neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged,
            true,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::RedactedAndPublished,
        ),
        (
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain,
            false,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted,
        ),
    ];
    for (phase, is_secret, status) in cases {
        let mut host = support::TestHost::new()?;
        let (command, idempotency, admission, content) = if is_secret {
            (secret_command()?, 83, 81, 82)
        } else {
            (support::mapped_command()?, 2, 1, 3)
        };
        let retained = retained_outcome(&host, 20, idempotency, phase);
        host.state.prior_outcomes.push(retained);
        let receipt = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(
                command,
                support::identity(admission),
                support::identity(content),
            ),
        ))?;
        let is_published = !matches!(
            status,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted
        );
        assert_eq!((receipt.status, receipt.persisted), (status, is_published));
        assert_eq!(host.atomic_calls, 0);
    }
    Ok(())
}

type Unrecorded = (
    Box<neural_stream_memory_ir_shell::ingestion::AdmissionReceipt>,
    Option<Box<neural_stream_memory_ir_shell::commit::RepositoryReceipt>>,
);

fn unrecorded(
    result: Result<
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    >,
) -> Result<Unrecorded, &'static str> {
    if let Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ReceiptUnrecorded {
        admission,
        repository,
    }) = result
    {
        Ok((admission, repository))
    } else {
        Err("a failed receipt write must return the unrecorded receipts")
    }
}

fn record_admission(
    host: &mut support::TestHost,
    receipt: &neural_stream_memory_ir_shell::ingestion::AdmissionReceipt,
) -> support::TestResult {
    neural_stream_memory_ir_shell::ingestion::AdmissionReceiptPort::record_admission_receipt(
        host, receipt,
    )
    .map_err(|_error| "the carried admission receipt must record")
}

// Pins that a failed admission-receipt write returns the receipt instead of
// an error without it, and that the caller can record it as returned.
#[test]
fn admission_receipt_write_failure_returns_the_unrecorded_receipt() -> support::TestResult {
    let mut command = support::mapped_command()?;
    command.authority.can_persist = false;
    let mut host = support::TestHost::new()?;
    host.fail_admission_receipt = true;
    let (admission, repository) = unrecorded(neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(1), support::identity(3)),
    ))?;
    assert_eq!(
        admission.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected
    );
    assert!(repository.is_none());
    assert_eq!(host.admission_receipts.len(), 0);
    host.fail_admission_receipt = false;
    record_admission(&mut host, &admission)?;
    assert_eq!(host.admission_receipts, [*admission]);
    Ok(())
}

// Pins, for quarantine, redaction and publication, that a failed admission
// receipt write returns the receipt of the effects already observed, the
// only record that recognises a retry, and that recording it repeats none.
#[test]
fn unrecorded_admission_receipt_leaves_each_effect_single() -> support::TestResult {
    let mut restricted = support::mapped_command()?;
    restricted.sensitivity = neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted;
    let cases = [
        (
            restricted,
            (1, 3),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
            (1, 0, 0),
        ),
        (
            secret_command()?,
            (81, 82),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::RedactedAndPublished,
            (1, 1, 1),
        ),
        (
            support::mapped_command()?,
            (1, 3),
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published,
            (0, 0, 1),
        ),
    ];
    for (command, (admission_byte, content_byte), status, effects) in cases {
        let mut host = support::TestHost::new()?;
        host.fail_admission_receipt = true;
        let (admission, repository) =
            unrecorded(neural_stream_memory_ir_shell::ingestion::execute(
                &mut host,
                request(
                    command,
                    support::identity(admission_byte),
                    support::identity(content_byte),
                ),
            ))?;
        assert_eq!(admission.status, status);
        assert!(repository.is_none());
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            effects
        );
        assert!(host.admission_receipts.is_empty());
        assert_eq!(
            admission.repository_receipt_blake3,
            host.repository_receipts
                .first()
                .map(|receipt| receipt.receipt_blake3.clone())
        );
        host.fail_admission_receipt = false;
        record_admission(&mut host, &admission)?;
        assert_eq!(host.admission_receipts, [*admission]);
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            effects
        );
    }
    Ok(())
}

// Pins that a failed repository receipt write still returns the admission
// receipt that links it, without recording that link before the receipt it
// names, and that recording both in order needs no second commit.
#[test]
fn unrecorded_repository_receipt_returns_both_receipts() -> support::TestResult {
    let mut host = support::TestHost::new()?;
    host.fail_repository_receipt = true;
    let (admission, repository) = unrecorded(neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            support::mapped_command()?,
            support::identity(1),
            support::identity(3),
        ),
    ))?;
    let repository = repository.ok_or("the unrecorded repository receipt must be returned")?;
    assert_eq!(
        repository.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(
        admission.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published
    );
    assert_eq!(
        admission.repository_receipt_blake3.as_deref(),
        Some(repository.receipt_blake3.as_str())
    );
    assert_eq!(host.atomic_calls, 1);
    assert!(host.repository_receipts.is_empty());
    assert!(host.admission_receipts.is_empty());
    host.fail_repository_receipt = false;
    neural_stream_memory_ir_shell::commit::ReceiptPort::record_receipt(&mut host, &repository)
        .map_err(|_error| "the carried repository receipt must record")?;
    record_admission(&mut host, &admission)?;
    assert_eq!(host.repository_receipts, [*repository]);
    assert_eq!(host.admission_receipts, [*admission]);
    assert_eq!(host.atomic_calls, 1);
    Ok(())
}

// Pins that a repository refusal after quarantine and redaction records the
// admission receipt of those effects, so a retry is replayed from it and
// quarantines and redacts only once.
#[test]
fn repository_refusal_after_redaction_records_the_quarantine() -> support::TestResult {
    let mut command = secret_command()?;
    command.repository_parent = support::epoch(99);
    let mut host = support::TestHost::new()?;
    let first = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            command.clone(),
            support::identity(81),
            support::identity(82),
        ),
    );
    assert!(matches!(
        first,
        Err(
            neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
                neural_stream_memory_ir_shell::commit::ExecutionFailure::Domain(
                    neural_stream_memory_ir_store_core::store::TransitionError::StaleParent
                )
            )
        )
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 0)
    );
    let [receipt] = host.admission_receipts.as_slice() else {
        return Err("the protective effects must have one admission receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined
    );
    assert!(receipt.quarantine_stored && receipt.information_loss);
    assert!(receipt.redaction_blake3.is_some());
    assert!(!receipt.persisted && receipt.repository_receipt_blake3.is_none());
    let mut retry = command;
    let mut recorded = prior(&retry);
    recorded.outcome = neural_stream_memory_ir_core::admission::PriorOutcome::Quarantined;
    retry.prior_admissions.push(recorded);
    let replay = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(retry, support::identity(81), support::identity(82)),
    )
    .map_err(|_error| "the recorded quarantine must replay")?;
    assert!(matches!(
        replay,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Replay(_)
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 0)
    );
    assert_eq!(host.admission_receipts.len(), 1);
    Ok(())
}

/// TestHost whose pointer port moves the pointer and then reports another
/// epoch, so the commit flow fails after a real publication.
struct MovedThenMismatched {
    inner: support::TestHost,
}

impl neural_stream_memory_ir_shell::ingestion::QuarantinePort for MovedThenMismatched {
    fn quarantine(
        &mut self,
        plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<
        neural_stream_memory_ir_shell::ingestion::QuarantineObservation,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    > {
        neural_stream_memory_ir_shell::ingestion::QuarantinePort::quarantine(&mut self.inner, plan)
    }
}

impl neural_stream_memory_ir_shell::ingestion::RedactionPort for MovedThenMismatched {
    fn redact(
        &mut self,
        command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        quarantine: &neural_stream_memory_ir_shell::ingestion::QuarantineObservation,
    ) -> Result<
        neural_stream_memory_ir_shell::ingestion::RedactionObservation,
        neural_stream_memory_ir_shell::ingestion::OperationFailure,
    > {
        neural_stream_memory_ir_shell::ingestion::RedactionPort::redact(
            &mut self.inner,
            command,
            quarantine,
        )
    }
}

impl neural_stream_memory_ir_shell::ingestion::AdmissionReceiptPort for MovedThenMismatched {
    fn record_admission_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::ingestion::AdmissionReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::ingestion::OperationFailure> {
        neural_stream_memory_ir_shell::ingestion::AdmissionReceiptPort::record_admission_receipt(
            &mut self.inner,
            receipt,
        )
    }
}

impl neural_stream_memory_ir_shell::commit::StatePort for MovedThenMismatched {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        neural_stream_memory_ir_shell::commit::StatePort::load_state(&mut self.inner)
    }
}

impl neural_stream_memory_ir_shell::commit::AtomicCommitPort for MovedThenMismatched {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[neural_stream_memory_ir_shell::commit::CanonicalWrite],
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AtomicObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        neural_stream_memory_ir_shell::commit::AtomicCommitPort::commit_atomically(
            &mut self.inner,
            plan,
            canonical,
        )
    }
}

impl neural_stream_memory_ir_shell::commit::AuthorityPort for MovedThenMismatched {
    fn current_authority(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::AuthorityObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        neural_stream_memory_ir_shell::commit::AuthorityPort::current_authority(
            &mut self.inner,
            plan,
        )
    }
}

impl neural_stream_memory_ir_shell::commit::ActivePointerPort for MovedThenMismatched {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<
        neural_stream_memory_ir_shell::commit::PointerObservation,
        neural_stream_memory_ir_shell::commit::ExecutionFailure,
    > {
        let mut observed =
            neural_stream_memory_ir_shell::commit::ActivePointerPort::publish_active(
                &mut self.inner,
                request,
            )?;
        observed.epoch = support::epoch(98);
        Ok(observed)
    }
}

impl neural_stream_memory_ir_shell::commit::ReceiptPort for MovedThenMismatched {
    fn record_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::commit::RepositoryReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::commit::ExecutionFailure> {
        neural_stream_memory_ir_shell::commit::ReceiptPort::record_receipt(&mut self.inner, receipt)
    }
}

// Pins each other repository refusal that comes before any repository
// effect (an unbound write context, an unreadable state): the quarantine
// and redaction are recorded as quarantined and the refusal is returned.
#[test]
fn refusal_before_any_repository_effect_records_the_quarantine() -> support::TestResult {
    for is_unbound in [true, false] {
        let mut host = support::TestHost::new()?;
        host.fail_load_state = !is_unbound;
        let admission = if is_unbound { 9 } else { 81 };
        let result = neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(
                secret_command()?,
                support::identity(admission),
                support::identity(82),
            ),
        );
        let is_refused =
            if is_unbound {
                matches!(
                result,
                Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
            )
            } else {
                matches!(
                    result,
                    Err(
                        neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
                            neural_stream_memory_ir_shell::commit::ExecutionFailure::LoadState
                        )
                    )
                )
            };
        assert!(is_refused);
        assert_eq!(
            (
                host.quarantine_calls,
                host.redaction_calls,
                host.atomic_calls
            ),
            (1, 1, 0)
        );
        let [receipt] = host.admission_receipts.as_slice() else {
            return Err("the protective effects must have one admission receipt");
        };
        assert_eq!(
            receipt.status,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined
        );
    }
    Ok(())
}

// Pins that when the quarantine receipt cannot be recorded either, the
// error keeps the repository refusal with the unrecorded receipt, and
// recording that receipt repeats no effect.
#[test]
fn refusal_with_failed_quarantine_receipt_returns_both() -> support::TestResult {
    let mut command = secret_command()?;
    command.repository_parent = support::epoch(99);
    let mut host = support::TestHost::new()?;
    host.fail_admission_receipt = true;
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(command, support::identity(81), support::identity(82)),
    );
    let Err(
        neural_stream_memory_ir_shell::ingestion::OperationFailure::RepositoryFailureUnrecorded {
            admission,
            failure,
        },
    ) = result
    else {
        return Err("the refusal and the unrecorded receipt must both be returned");
    };
    assert!(matches!(
        *failure,
        neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
            neural_stream_memory_ir_shell::commit::ExecutionFailure::Domain(
                neural_stream_memory_ir_store_core::store::TransitionError::StaleParent
            )
        )
    ));
    assert_eq!(
        admission.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined
    );
    assert!(host.admission_receipts.is_empty());
    host.fail_admission_receipt = false;
    record_admission(&mut host, &admission)?;
    assert_eq!(host.admission_receipts, [*admission]);
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 0)
    );
    Ok(())
}

// Pins that a pointer observation that does not bind the request after the
// commit (here the pointer moved, then its observation named another
// epoch) drops no receipt: the repository receipt records the publication
// as uncertain, and the admission receipt, of a redacted or a
// plain input alike, is accepted-not-persisted, links it, and is not
// recorded as quarantined.
#[test]
fn failure_after_publication_is_not_recorded_as_quarantined() -> support::TestResult {
    for is_secret in [true, false] {
        let mut host = MovedThenMismatched {
            inner: support::TestHost::new()?,
        };
        let parent = host.inner.state.active_epoch.identity();
        let (command, admission, content, effects) = if is_secret {
            (secret_command()?, 81, 82, (1, 1, 1))
        } else {
            (support::mapped_command()?, 1, 3, (0, 0, 1))
        };
        let receipt = observed_receipt(neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(
                command,
                support::identity(admission),
                support::identity(content),
            ),
        ))?;
        assert_ne!(host.inner.state.active_epoch.identity(), parent);
        assert_eq!(
            (
                host.inner.quarantine_calls,
                host.inner.redaction_calls,
                host.inner.atomic_calls
            ),
            effects
        );
        let [repository] = host.inner.repository_receipts.as_slice() else {
            return Err("the commit must have one repository receipt");
        };
        assert_eq!(
            repository.status,
            neural_stream_memory_ir_shell::commit::ExecutionStatus::PublicationUncertain
        );
        assert_eq!(
            (receipt.status, receipt.decision, receipt.persisted),
            (
                neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted,
                "accept",
                false
            )
        );
        assert_eq!(
            receipt.repository_receipt_blake3.as_deref(),
            Some(repository.receipt_blake3.as_str())
        );
        assert_eq!(
            (
                receipt.quarantine_stored,
                receipt.redaction_blake3.is_some()
            ),
            (is_secret, is_secret)
        );
        assert_eq!(host.inner.admission_receipts, [receipt]);
    }
    Ok(())
}

// Pins that a failure after the redacted replacement may have been committed
// (here the atomic port committed, then failed) is not recorded as
// quarantined: the receipt says only that publication was not observed,
// and the failure is returned.
#[test]
fn failure_after_commit_is_not_recorded_as_quarantined() -> support::TestResult {
    let mut host = support::TestHost::new()?;
    host.post_commit_hook = Some(|_host| Err("the atomic port fails after committing"));
    let result = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        request(
            secret_command()?,
            support::identity(81),
            support::identity(82),
        ),
    );
    assert!(matches!(
        result,
        Err(
            neural_stream_memory_ir_shell::ingestion::OperationFailure::Repository(
                neural_stream_memory_ir_shell::commit::ExecutionFailure::FixtureInput
            )
        )
    ));
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, 1, 1)
    );
    let receipt = only_receipt(&host)?;
    assert_eq!(
        (
            receipt.status,
            receipt.decision,
            receipt.persisted,
            receipt.quarantine_stored
        ),
        (
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted,
            "accept",
            false,
            true
        )
    );
    assert!(receipt.redaction_blake3.is_some() && receipt.repository_receipt_blake3.is_none());
    Ok(())
}

// Pins all repository request bindings before an atomic write can occur.
#[test]
fn repository_rejects_each_unbound_persistence_fact() -> support::TestResult {
    let admission = request(
        support::mapped_command()?,
        support::identity(9),
        support::identity(3),
    );
    let content = request(
        support::mapped_command()?,
        support::identity(1),
        support::identity(9),
    );
    let mut authority = request(
        support::mapped_command()?,
        support::identity(1),
        support::identity(3),
    );
    authority.repository.authority.decision_identity = support::identity(9);
    let mut policy = request(
        support::mapped_command()?,
        support::identity(1),
        support::identity(3),
    );
    policy.repository.policy.policy_identity = support::identity(9);

    for request in [admission, content, authority, policy] {
        let mut host = support::TestHost::new()?;
        let result = neural_stream_memory_ir_shell::ingestion::execute(&mut host, request);
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::ingestion::OperationFailure::ObservationMismatch)
        ));
        assert_eq!(host.atomic_calls, 0);
    }
    Ok(())
}

// The repository context must bind the plan's admission, content, authority
// and policy facts. The mutation sweep left both binding pairs unpinned, so a
// context naming another fact could have reached the transaction.
#[test]
fn a_repository_context_binding_another_fact_is_refused() -> support::TestResult {
    use neural_stream_memory_ir_shell::ingestion::{OperationFailure, VersionedWriteContext};

    let command = support::mapped_command()?;
    let mut host = support::TestHost::new()?;
    assert!(
        neural_stream_memory_ir_shell::ingestion::execute(
            &mut host,
            request(command.clone(), support::identity(1), support::identity(3)),
        )
        .is_ok(),
        "the control context must run"
    );

    type Change = fn(&mut VersionedWriteContext);
    let cases: [(&str, Change); 4] = [
        ("admission", |context| {
            context.admission_identity = support::identity(9);
        }),
        ("content", |context| {
            context.content_identity = support::identity(9);
        }),
        ("authority", |context| {
            context.authority.decision_identity = support::identity(9);
        }),
        ("policy", |context| {
            context.policy.policy_identity = support::identity(9);
        }),
    ];
    for (label, change) in cases {
        let mut request = request(command.clone(), support::identity(1), support::identity(3));
        change(&mut request.repository);
        let mut host = support::TestHost::new()?;
        let refused = neural_stream_memory_ir_shell::ingestion::execute(&mut host, request);
        assert!(
            matches!(refused, Err(OperationFailure::ObservationMismatch)),
            "{label}: {refused:?}"
        );
        assert_eq!(host.atomic_calls, 0, "{label} ran an atomic effect");
    }
    Ok(())
}
