//! Evidence admission, candidate patching, and deterministic conflict policy.

type Kind = neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind;

/// Evidence roster: role, source role, content byte, artifact, record kind.
const EVIDENCE: [(&str, &str, u8, &str, Kind); 3] = [
    (
        "observation",
        "instrument",
        40,
        "evidence-observation",
        Kind::Observation,
    ),
    (
        "assertion",
        "principal",
        41,
        "evidence-assertion",
        Kind::Assertion,
    ),
    (
        "execution",
        "executor",
        42,
        "evidence-execution",
        Kind::Execution,
    ),
];

fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, super::super::Error> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("pilot", value)
        .map_err(|_error| super::super::Error::Fixture("domain text"))
}

fn envelope(
    entry: (&str, &str, u8, &str, Kind),
) -> Result<crate::ingestion::DecodedInboundEnvelope, super::super::Error> {
    let (role, source_role, byte, artifact, kind) = entry;
    let payload = neural_stream_memory_ir_contracts_core::contracts::admit_evidence(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version:
                neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
            content: text(artifact)?,
            inputs: Vec::new(),
            references: Vec::new(),
            evidence_kind: Some(kind),
            attachment_identity: None,
        },
    )
    .map_err(|_error| super::super::Error::Fixture("evidence payload"))?;
    debug_assert!(!artifact.is_empty());
    debug_assert_ne!(byte, 0);
    Ok(crate::ingestion::DecodedInboundEnvelope {
        schema: "neural-stream.memory-evidence-input.v1".to_string(),
        adapter_identity: crate::ingestion::KAMACITE_SOURCE_ADAPTER.to_string(),
        role: role.to_string(),
        source_role: source_role.to_string(),
        admission_digest: [byte.wrapping_add(100); 32],
        artifact_id: artifact.to_string(),
        idempotency_digest: [byte.wrapping_add(110); 32],
        payload,
        content_digest: [byte; 32],
        source_digest: [byte.wrapping_add(120); 32],
        authenticated: true,
        authentication_digest: Some([byte.wrapping_add(130); 32]),
        provenance_digests: vec![[byte.wrapping_add(140); 32]],
        provenance_digest: [byte.wrapping_add(150); 32],
        valid_from: Some(90),
        valid_until: Some(300),
        captured_at: Some(100),
        recorded_at: Some(110),
        temporal_digest: [byte.wrapping_add(160); 32],
        sensitivity: crate::ingestion::DecodedSensitivity::Public,
    })
}

fn admission_context(
    host: &super::super::simulator::Host,
    control: super::Control,
) -> crate::ingestion::AdmissionContext {
    crate::ingestion::AdmissionContext {
        authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
            decision_identity: super::super::id(0x48),
            allowed_roles: vec![
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation,
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion,
                neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution,
            ],
            can_admit: true,
            can_persist: control != super::Control::UnauthorizedEvidence,
            observed_at: 100,
            valid_until: 200,
        },
        repository_parent: host.state.active_epoch.identity(),
        policy_identity: super::super::id(0x40),
        prior_admissions: Vec::new(),
    }
}

const fn admission_policy() -> neural_stream_memory_ir_core::admission::Policy {
    neural_stream_memory_ir_core::admission::Policy {
        policy_identity: super::super::id(0x40),
        max_provenance: 8,
        max_prior_admissions: 16,
        max_input_age_seconds: 1_000,
        max_future_skew_seconds: 10,
        quarantine_restricted: true,
        allow_redacted: false,
    }
}

fn write_context(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
) -> crate::ingestion::VersionedWriteContext {
    let seed = command.content_identity;
    debug_assert!(!super::super::is_zero(seed));
    debug_assert_eq!(command.content_identity, seed);
    let derive = |label: &str| {
        super::super::bind(
            &format!("neural-stream.pilot-admission-{label}.v1"),
            &[seed],
        )
    };
    crate::ingestion::VersionedWriteContext {
        admission_identity: command.admission_identity,
        content_identity: command.content_identity,
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(derive(
                "transaction",
            )),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            derive("request"),
        ),
        new_epoch_identity: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            derive("epoch"),
        ),
        next_artifact_set_identity: derive("artifacts"),
        next_graph_identity: derive("graph"),
        next_status_set_identity: derive("statuses"),
        event_identity: derive("event"),
        authority: super::super::simulator::persistence::repository_authority(),
        current_time: 110,
        policy: super::super::simulator::persistence::repository_policy(),
    }
}

/// Admit, persist, and publish every roster evidence item through ingestion.
pub(super) fn admission(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    if let Some(denial) = super::admit(run, host, "evidence-persist") {
        return Ok(super::Step::Denied(denial));
    }
    let mut outputs = Vec::with_capacity(EVIDENCE.len());
    for entry in EVIDENCE {
        let mut inbound = envelope(entry)?;
        if run.control == super::Control::MalformedEvidence {
            inbound.schema = "http.request.v1".to_string();
        }
        if run.control == super::Control::ForgedSourceRole && entry.2 == 42 {
            inbound.source_role = "model".to_string();
        }
        let command =
            match crate::ingestion::map_inbound(inbound, admission_context(host, run.control)) {
                Ok(command) => command,
                Err(error) => return Ok(super::Step::Denied(format!("inbound:{error:?}"))),
            };
        let context = write_context(&command);
        let request = crate::ingestion::AdmissionRequest::new(
            command,
            admission_policy(),
            context,
            crate::ingestion::KAMACITE_SOURCE_ADAPTER.to_string(),
        );
        let content = request.command.content_identity;
        let receipt = match crate::ingestion::execute(host, request) {
            Ok(crate::ingestion::AdmissionOutcome::Observed(receipt)) => receipt,
            Ok(crate::ingestion::AdmissionOutcome::Replay(replayed)) => {
                return Ok(super::Step::Denied(format!(
                    "admission:replay:{replayed:?}"
                )));
            }
            Err(error) => return Ok(super::Step::Denied(format!("admission:{error:?}"))),
        };
        if receipt.status != crate::ingestion::AdmissionStatus::Published {
            return Ok(super::Step::Denied(format!(
                "admission:{}",
                receipt.rejection.unwrap_or("not-published")
            )));
        }
        outputs.push(content);
        outputs.push(super::super::Domain("receipt").named(&receipt.receipt_blake3));
        run.context.evidence.push((content, entry.3.to_string()));
    }
    debug_assert_eq!(run.context.evidence.len(), EVIDENCE.len());
    debug_assert_eq!(outputs.len(), EVIDENCE.len().saturating_mul(2));
    run.context.parent_epoch = Some(host.state.active_epoch.identity());
    let input = super::super::bind(
        "neural-stream.pilot-evidence-input.v1",
        &EVIDENCE.map(|entry| super::super::id(entry.2)),
    );
    let output = super::super::bind("neural-stream.pilot-admission.v1", &outputs);
    Ok(super::observed(
        [
            input,
            output,
            super::super::id(0x40),
            super::super::id(0x48),
        ],
        format!("published-evidence={}", run.context.evidence.len()),
    ))
}

/// Compile the candidate memory patch over the observed admitted evidence.
pub(super) fn patch(run: &mut super::Run) -> Result<super::Step, super::super::Error> {
    let admitted = run
        .context
        .evidence
        .iter()
        .map(|entry| entry.0)
        .collect::<Vec<_>>();
    let epoch = run
        .context
        .parent_epoch
        .ok_or(super::super::Error::Fixture("admitted epoch"))?;
    let mut input = crate::patch::fixture::sample::compile_input();
    input.model_request.parent_epoch = epoch;
    input.closed_epoch = epoch;
    input.validation.current_epoch = epoch;
    for note in &mut input.notes {
        note.epoch = epoch;
    }
    for fact in &mut input.validation.evidence {
        fact.admitted = admitted.contains(&fact.identity);
    }
    let authority = input.validation.authority.decision_identity;
    let mut draft = crate::patch::fixture::sample::proposal();
    draft.parent_epoch = epoch;
    if run.control == super::Control::ModelSelfPromotion {
        let role = neural_stream_memory_ir_core::patch::EvidenceRole::ModelNote;
        if let Some(reference) = draft
            .operations
            .first_mut()
            .and_then(|operation| operation.evidence.support.first_mut())
        {
            reference.role = role;
        }
    }
    let mut proposer = crate::patch::fixture::Proposer::new(draft);
    let plan = match crate::patch::compile(&mut proposer, input) {
        Ok(plan) => plan,
        Err(error) => return Ok(super::Step::Denied(format!("patch:{error:?}"))),
    };
    let output = super::super::Domain("neural-stream.pilot-patch.v1")
        .named(&format!("{:?}", plan.candidate));
    debug_assert!(!plan.transaction_begun);
    debug_assert!(!plan.candidate.has_promotion_authority());
    let detail = format!(
        "operations={} checks={}",
        plan.candidate.operations.len(),
        plan.checks.len()
    );
    let policy = plan.candidate.policy;
    run.context.patch = Some(plan);
    Ok(super::observed(
        [
            super::super::bind("neural-stream.pilot-patch-input.v1", &admitted),
            output,
            policy,
            authority,
        ],
        detail,
    ))
}

#[cfg(test)]
mod tests {
    fn host() -> Result<super::super::super::simulator::Host, super::super::super::Error> {
        let root = crate::pilot::compose(&crate::pilot::declaration())?;
        super::super::super::simulator::Host::new(root.composition())
    }

    #[test]
    // The admission policy does not permit redacted evidence in this path.
    fn evidence_admission_policy_disallows_redaction() {
        assert!(!super::admission_policy().allow_redacted);
    }

    #[test]
    // Forged executor provenance is rejected only at the execution evidence row.
    fn forged_source_role_is_rejected_after_valid_evidence()
    -> Result<(), super::super::super::Error> {
        let mut host = host()?;
        let mut run = super::super::Run::new(super::super::Control::ForgedSourceRole);
        let outcome = super::admission(&mut run, &mut host)?;
        assert!(matches!(outcome, super::super::Step::Denied(_)));
        assert_eq!(run.context.evidence.len(), 2);
        Ok(())
    }
}
