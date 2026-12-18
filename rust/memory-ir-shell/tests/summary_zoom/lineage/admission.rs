mod facts;

fn assert_preflight_rejection(
    mut host: super::super::ingestion_support::TestHost,
    request: neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    source_request: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
    expected: &str,
) {
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        candidate,
        proposed,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("preflight rejection")),
        expected
    );
    assert!(
        host.query_epochs.is_empty(),
        "preflight must precede repository scans"
    );
    assert_eq!(host.atomic_calls, 0);
}

fn assert_admission_binding_error(
    mut host: super::super::ingestion_support::TestHost,
    request: neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    source_request: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) {
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("binding mismatch")),
        "Binding"
    );
    assert_eq!(host.atomic_calls, 0);
}

// Pins the model-derived role and command role before any authoritative scan.
#[test]
fn lineage_roles_are_rejected_before_scanning() -> super::fixture::TestResult<()> {
    let (host, request, source, policy, candidate) = super::fixture::sample()?;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::VerifiedClaim,
        "Lineage(FalseRole)",
    );

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.role = neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Lineage(FalseRole)",
    );
    Ok(())
}

// Pins the source and payload role pair required for candidate admission.
#[test]
fn lineage_source_and_family_are_rejected_before_scanning() -> super::fixture::TestResult<()> {
    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.source.role = neural_stream_memory_ir_core::admission::SourceRole::Instrument;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Lineage(FalseRole)",
    );

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    let original = request.command.payload;
    request.command.payload =
        neural_stream_memory_ir_contracts_core::contracts::admit_verified_claim(
            neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
                schema_version: 1,
                content: original.content().clone(),
                inputs: Vec::new(),
                references: original.references().to_vec(),
                evidence_kind: None,
                attachment_identity: Some(candidate.manifest),
            },
        )
        .map_err(|_| "verified fixture payload")?;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Lineage(FalseRole)",
    );
    Ok(())
}

// Pins that both content and provenance authority are required before scanning.
#[test]
fn lineage_query_requires_content_and_provenance_fields() -> super::fixture::TestResult<()> {
    for field in [
        neural_stream_memory_ir_query_core::query::Field::Content,
        neural_stream_memory_ir_query_core::query::Field::Provenance,
    ] {
        let (host, request, mut source, policy, candidate) = super::fixture::sample()?;
        source.filters.fields.retain(|present| *present != field);
        source.authority.allowed_fields = source.filters.fields.clone();
        assert_preflight_rejection(
            host,
            request,
            source,
            policy,
            &candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            "Binding",
        );
    }
    Ok(())
}

// Pins epoch, policy, and repository-parent binding before query execution.
#[test]
fn lineage_plan_bindings_are_checked_before_scanning() -> super::fixture::TestResult<()> {
    let (host, request, source, policy, mut candidate) = super::fixture::sample()?;
    candidate.epoch = super::super::support::epoch(3);
    let mut request = request;
    request.command.repository_parent = candidate.epoch;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Binding",
    );

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.policy_identity = super::super::support::id(99);
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Binding",
    );

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.repository_parent = super::super::support::epoch(3);
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Binding",
    );
    Ok(())
}

// Pins both command and plan authority identities before query execution.
#[test]
fn lineage_authority_bindings_are_checked_before_scanning() -> super::fixture::TestResult<()> {
    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.authority.decision_identity = super::super::support::id(99);
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Binding",
    );

    let (host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
    candidate.authority = super::super::support::id(99);
    request.command.authority.decision_identity = candidate.authority;
    assert_preflight_rejection(
        host,
        request,
        source,
        policy,
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        "Binding",
    );
    Ok(())
}

// Pins candidate bytes, manifest, payload attachment, and provenance bindings.
#[test]
fn canonical_write_rejects_each_mismatched_binding() -> super::fixture::TestResult<()> {
    let (host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
    candidate.content = super::super::support::id(99);
    request.command.content_identity = candidate.content;
    request.repository.content_identity = candidate.content;
    assert_admission_binding_error(host, request, source, policy, &candidate);

    let (host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
    candidate.manifest = super::super::support::id(99);
    let attachment = candidate.manifest;
    super::fixture::rebind_payload_with_attachment(&mut candidate, &mut request, attachment)?;
    assert_admission_binding_error(host, request, source, policy, &candidate);

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.content_identity = super::super::support::id(99);
    assert_admission_binding_error(host, request, source, policy, &candidate);

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.provenance_identity = super::super::support::id(99);
    assert_admission_binding_error(host, request, source, policy, &candidate);

    let (host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
    super::fixture::rebind_payload_with_attachment(
        &mut candidate,
        &mut request,
        super::super::support::id(99),
    )?;
    assert_admission_binding_error(host, request, source, policy, &candidate);

    let (host, mut request, source, policy, candidate) = super::fixture::sample()?;
    request.command.provenance.clear();
    assert_admission_binding_error(host, request, source, policy, &candidate);
    Ok(())
}

fn rebind_payload_with_extra_reference(
    candidate: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    request: &mut neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    extra: neural_stream_memory_ir_contracts_core::contracts::ArtifactReference,
) -> super::fixture::TestResult<()> {
    let original = &request.command.payload;
    let mut references = original.references().to_vec();
    references.push(extra);
    let payload = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: 1,
            content: original.content().clone(),
            inputs: Vec::new(),
            references,
            evidence_kind: None,
            attachment_identity: Some(candidate.manifest),
        },
    )
    .map_err(|_| "payload with an extra reference")?;
    let bytes = neural_stream_memory_ir_shell::kamacite::families::project_payload(
        &payload,
        candidate.policy,
    )
    .map_err(|_| "payload projection")?
    .canonical_preserves;
    candidate.content = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(&bytes).as_bytes(),
    );
    request.command.payload = payload;
    request.command.content_identity = candidate.content;
    request.repository.content_identity = candidate.content;
    Ok(())
}

// Pins that the admitted payload names no reference beyond those its lineage
// derives and verifies, whatever the extra reference's role.
#[test]
fn canonical_write_rejects_references_beyond_the_candidate() -> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    let outcome = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "derived references admitted")?;
    assert!(matches!(
        outcome,
        neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt)
            if receipt.persisted
                && receipt.status == neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published
    ));
    for extra in [
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            super::super::support::id(99),
        ),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Predecessor,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            super::super::support::id(98),
        ),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            super::super::support::id(97),
        ),
    ] {
        let (host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
        rebind_payload_with_extra_reference(&mut candidate, &mut request, extra)?;
        assert_admission_binding_error(host, request, source, policy, &candidate);
    }
    Ok(())
}

// Pins mapping of malformed query plans and source digest failures to unavailable.
#[test]
fn query_and_source_content_failures_are_unavailable() -> super::fixture::TestResult<()> {
    let (mut host, request, mut source, policy, candidate) = super::fixture::sample()?;
    source.bounds.page_items = 0;
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("invalid query")),
        "Unavailable"
    );

    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    host.source_bytes[0].push(0);
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("changed source")),
        "Unavailable"
    );
    Ok(())
}

fn declared_restricted_summary_stays_protected(
    declared: neural_stream_memory_ir_core::admission::SensitivityFacts,
    expected_status: neural_stream_memory_ir_shell::ingestion::AdmissionStatus,
    expected_decision: &'static str,
    expected_rejection: Option<&'static str>,
    expected_redaction: bool,
) -> super::fixture::TestResult<()> {
    let (mut host, mut request, mut source, policy, candidate) = super::fixture::sample()?;
    for record in &mut host.source_records {
        record.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    }
    source.filters.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.authority.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    request.command.sensitivity = declared;
    let node_facts = neural_stream_memory_ir_core::summary_zoom::admission::Facts {
        content: candidate.content,
        principal: source.principal_identity,
        authority: super::super::support::id(70),
        policy: super::super::support::id(73),
        observed_at: 100,
        authority_until: 200,
        authorized: true,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        scopes: vec![
            neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "fixture",
                "task:zoom",
            )
            .map_err(|_| "restricted node scope")?,
        ],
        derive_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        derive_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        retention: neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(10),
            until: Some(80),
        },
        recorded_at: 100,
        record_until: None,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        dependencies_valid: true,
        conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
    };
    host.admission_overrides.push((
        "derived-note".to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(
            super::super::support::epoch(2),
        ),
        node_facts.clone(),
    ));
    host.admission_overrides.push((
        "derived-note".to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        node_facts,
    ));
    let outcome = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "declared restricted publication")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("declared restricted receipt");
    };
    assert_eq!(receipt.status, expected_status);
    assert_eq!(receipt.decision, expected_decision);
    assert_eq!(receipt.rejection, expected_rejection);
    assert_eq!((receipt.persisted,), (false,));
    assert_eq!((receipt.quarantine_stored,), (true,));
    assert_eq!((receipt.raw_retrieval_exposed,), (false,));
    assert_eq!(receipt.redaction_adapter.is_some(), expected_redaction);
    assert_eq!(receipt.information_loss, expected_redaction);
    assert_eq!(
        (
            host.quarantine_calls,
            host.redaction_calls,
            host.atomic_calls
        ),
        (1, if expected_redaction { 1 } else { 0 }, 0)
    );
    Ok(())
}

// Pins that restricted declaration reaches quarantine without public publication.
#[test]
fn restricted_summary_remains_declared() -> super::fixture::TestResult<()> {
    declared_restricted_summary_stays_protected(
        neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Quarantined,
        "quarantine",
        None,
        false,
    )
}

// Pins secret detection's redaction attempt and rejected mismatched replacement.
#[test]
fn secret_detected_summary_remains_declared() -> super::fixture::TestResult<()> {
    declared_restricted_summary_stays_protected(
        neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected {
            detector_identity: super::super::support::id(99),
        },
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected,
        "reject",
        Some("payload-role-mismatch"),
        true,
    )
}

// Pins source-version graph validation before publication authority is applied.
#[test]
fn stale_source_graph_refuses_admission_before_source_reads() -> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    host.graph_missing_before_source_read = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("missing source graph")),
        "Unavailable"
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// Pins a second source graph check immediately before the atomic admission path.
#[test]
fn changed_source_graph_refuses_publication() -> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    host.graph_missing_at_read = Some(2);
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("second graph read")),
        "Unavailable"
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// r[verify summary_zoom.lineage.fabricated_summary_asserts_original_observation]
#[test]
fn false_role_never_reads_source_or_commits() -> super::super::ingestion_support::TestResult {
    let (mut host, request, source_request, policy, candidate) = super::fixture::sample()?;
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::VerifiedClaim,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("false role")),
        "Lineage(FalseRole)"
    );
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

// r[verify summary_zoom.lineage.fabricated_summary_asserts_original_observation]
#[test]
fn model_cannot_label_direct_observation_through_generic_ingestion()
-> super::fixture::TestResult<()> {
    let mut command = super::super::ingestion_support::mapped_command()?;
    command.role = neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation;
    command.source.role = neural_stream_memory_ir_core::admission::SourceRole::Model;
    let repository = super::super::ingestion_support::write_context(
        command.admission_identity,
        command.content_identity,
    );
    let mut host = super::super::ingestion_support::TestHost::new()?;
    let outcome = neural_stream_memory_ir_shell::ingestion::execute(
        &mut host,
        neural_stream_memory_ir_shell::ingestion::AdmissionRequest::new(
            command,
            super::super::ingestion_support::admission_policy(),
            repository,
            "fixture-inbound".to_string(),
        ),
    )
    .map_err(|_| "rejection operation")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("rejection receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Rejected
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn invalid_span_or_missing_child_never_commits_and_failed_effect_stores_no_bytes()
-> super::fixture::TestResult<()> {
    let (mut host, request, source_request, policy, mut candidate) = super::fixture::sample()?;
    candidate.leaves[0].end_bytes = 500;
    let invalid_span = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", invalid_span.expect_err("invalid source span")),
        "Unavailable"
    );
    assert_eq!(host.atomic_calls, 0);
    let (mut host, request, source_request, policy, mut candidate) = super::fixture::sample()?;
    candidate.children.swap(0, 1);
    let missing_child = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", missing_child.expect_err("missing child")),
        "Unavailable"
    );
    assert_eq!(host.atomic_calls, 0);
    let (mut host, request, source_request, policy, candidate) = super::fixture::sample()?;
    host.atomic_fails = true;
    let outcome = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "failed effect receipt")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("failure receipt");
    };
    assert_eq!((receipt.persisted,), (false,));
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::AcceptedNotPersisted
    );
    assert!(host.canonical.is_empty());
    Ok(())
}

// r[verify summary_zoom.lineage.fabricated_summary_asserts_original_observation]
#[test]
fn generic_derived_summary_without_validated_bundle_cannot_write() -> super::fixture::TestResult<()>
{
    let (mut host, request, _, _, _) = super::fixture::sample()?;
    let result = neural_stream_memory_ir_shell::ingestion::execute(&mut host, request);
    assert_eq!(
        format!("{:?}", result.expect_err("missing validated lineage")),
        "DerivedSummaryMissingLineage"
    );
    assert!(host.canonical.is_empty());
    assert_eq!((host.atomic_calls, host.source_reads), (0, 0));
    Ok(())
}

// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn mismatched_source_digest_or_manifest_identity_cannot_write() -> super::fixture::TestResult<()> {
    let (mut host, request, query, policy, candidate) = super::fixture::sample()?;
    host.source_bytes[0].push(0);
    let changed_source = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: query,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", changed_source.expect_err("changed source digest")),
        "Unavailable"
    );
    assert_eq!(host.atomic_calls, 0);
    let (mut host, request, query, policy, mut candidate) = super::fixture::sample()?;
    candidate.manifest = super::super::support::id(22);
    let changed_manifest = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: query,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!(
            "{:?}",
            changed_manifest.expect_err("changed manifest identity")
        ),
        "Binding"
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// Pins generated-record identity validation before canonical publication.
#[test]
fn admission_rejects_unverified_generation_record() -> super::fixture::TestResult<()> {
    let (mut host, mut request, source, policy, mut candidate) = super::fixture::sample()?;
    let spans = candidate
        .leaves
        .iter()
        .map(|leaf| {
            let index = host
                .source_records
                .iter()
                .position(|record| record.content_identity == leaf.source)
                .ok_or("missing source record")?;
            host.source_bytes
                .get(index)
                .map(Vec::as_slice)
                .ok_or("missing source bytes")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let template = neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed,
        prefix: b"summary:".to_vec(),
        separator: b"|".to_vec(),
        suffix: Vec::new(),
    };
    let rendered_input =
        neural_stream_memory_ir_core::summary_zoom::generation::render(&template, &spans)
            .map_err(|_| "rendered input")?;
    let output = b"generated summary".to_vec();
    let input_manifest_bytes = b"untrusted manifest".to_vec();
    candidate.generation = Some(
        neural_stream_memory_ir_core::summary_zoom::generation::Record {
            repository_parent: candidate.epoch,
            input_manifest: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(&input_manifest_bytes).as_bytes(),
            ),
            input_manifest_bytes,
            input_children: Vec::new(),
            raw_order: Vec::new(),
            raw_artifacts: Vec::new(),
            template,
            template_identity: super::super::support::id(90),
            rendered_input: rendered_input.clone(),
            input_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(&rendered_input).as_bytes(),
            ),
            model_revision: super::super::support::id(91),
            decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
                max_output_tokens: 32,
                temperature_ppm: 0,
                top_p_ppm: 1_000_000,
                top_k: 0,
                seed: 7,
            },
            output: output.clone(),
            output_identity: super::super::support::id(92),
        },
    );
    let manifest = neural_stream_memory_ir_shell::summary_zoom::canonical_manifest(&candidate)
        .map_err(|_| "manifest encode")?;
    candidate.manifest = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(&manifest).as_bytes(),
    );
    let attachment = candidate.manifest;
    super::fixture::rebind_payload_with_attachment(&mut candidate, &mut request, attachment)?;

    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("invalid generation record")),
        "Binding"
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

// Pins generated-input replay before canonical publication.
#[test]
fn generated_input_is_replayed_before_admission() -> super::fixture::TestResult<()> {
    let (mut model_host, _, source, policy, base) = super::fixture::sample()?;
    model_host.model_output = b"original untrusted note".to_vec();
    let outcome = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut model_host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::helpers::node_selection(&source, policy, 22),
            candidate: base,
            invocation: super::helpers::invocation(super::helpers::template()),
            intent: super::helpers::intent_for("generated-a", super::super::support::epoch(2), 22)?,
        },
    )
    .map_err(|_| "generate candidate")?;
    let neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Published {
        candidate,
        receipt,
    } = outcome
    else {
        return Err("generation was not published");
    };
    if !receipt.persisted {
        return Err("generation was not persisted");
    }
    let mut candidate = *candidate;
    let generation = candidate.generation.as_mut().ok_or("generation record")?;
    generation.rendered_input.push(b'!');
    generation.input_identity =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(&generation.rendered_input).as_bytes(),
        );
    let manifest = neural_stream_memory_ir_shell::summary_zoom::canonical_manifest(&candidate)
        .map_err(|_| "manifest encode")?;
    candidate.manifest = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(&manifest).as_bytes(),
    );

    let (mut host, mut admission, source, policy, _) = super::fixture::sample()?;
    let attachment = candidate.manifest;
    super::fixture::rebind_payload_with_attachment(&mut candidate, &mut admission, attachment)?;
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        admission,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert_eq!(
        format!("{:?}", result.expect_err("input render mismatch")),
        "Binding"
    );
    assert_eq!(host.atomic_calls, 0);
    Ok(())
}

#[test]
fn replay_of_equal_inputs_reproduces_canonical_bytes() -> super::fixture::TestResult<()> {
    let (mut first, request, source, policy, candidate) = super::fixture::sample()?;
    let (mut second, replay, other_source, other_policy, other_candidate) =
        super::fixture::sample()?;
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut first,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "first admission")?;
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut second,
        replay,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: other_source,
            policy: other_policy,
        },
        &other_candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "second admission")?;
    assert_eq!(
        first.canonical[0].1.content(),
        second.canonical[0].1.content()
    );
    assert_eq!(
        first.canonical[0].1.manifest(),
        second.canonical[0].1.manifest()
    );
    Ok(())
}
