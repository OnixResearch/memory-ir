// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn accepted_candidate_reads_original_spans_under_rotated_authority()
-> super::fixture::TestResult<()> {
    let (mut host, request, source_request, policy, candidate) = super::fixture::sample()?;
    let artifact = request.command.artifact_id.clone();
    let outcome = neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source_request.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admit")?;
    let neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt) = outcome
    else {
        return Err("observed admission");
    };
    assert_eq!((receipt.persisted,), (true,));
    assert_eq!(host.canonical.len(), 1);
    let mut read = source_request.clone();
    read.epoch = super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    read.authority.decision_identity = super::super::support::id(9);
    let mut sources = source_request;
    sources.authority.decision_identity = super::super::support::id(9);
    let observed = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: sources,
            policy,
        },
        &artifact,
    )
    .map_err(|_| "inspect")?;
    assert_eq!(observed, candidate);
    assert_eq!(host.content_reads, 1);
    assert_eq!(
        host.query_epochs,
        [
            super::super::support::epoch(2),
            super::super::support::epoch(22),
            super::super::support::epoch(2)
        ]
    );
    assert!(host.accelerator_epochs.is_empty());
    Ok(())
}

fn committed_fixture() -> super::fixture::TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_contracts_core::ArtifactId,
)> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    let artifact = request.command.artifact_id.clone();
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "candidate admission")?;
    let mut source = source;
    source.authority.decision_identity = super::super::support::id(9);
    let mut node = super::helpers::node_selection(&source, policy, 22);
    node.request.authority.decision_identity = super::super::support::id(9);
    Ok((host, node.request, source, policy, artifact))
}

fn inspect_candidate(
    host: &mut super::super::ingestion_support::TestHost,
    node: neural_stream_memory_ir_query_core::query::Request,
    source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
> {
    neural_stream_memory_ir_shell::summary_zoom::inspect(
        host,
        node,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
            request: source,
            policy,
        },
        artifact,
    )
}

// Pins content and provenance authorization before either node or source scans.
#[test]
fn inspection_requires_content_and_provenance_fields() -> super::fixture::TestResult<()> {
    for field in [
        neural_stream_memory_ir_query_core::query::Field::Content,
        neural_stream_memory_ir_query_core::query::Field::Provenance,
    ] {
        let (mut host, mut node, source, policy, artifact) = committed_fixture()?;
        let scans_before = host.query_epochs.len();
        node.filters.fields.retain(|present| *present != field);
        node.authority.allowed_fields = node.filters.fields.clone();
        assert_eq!(
            format!(
                "{:?}",
                inspect_candidate(&mut host, node, source, policy, &artifact)
                    .expect_err("missing node field")
            ),
            "Unavailable"
        );
        assert_eq!(host.query_epochs.len(), scans_before);
        assert_eq!(host.content_reads, 0);
    }

    let (mut host, node, mut source, policy, artifact) = committed_fixture()?;
    let scans_before = host.query_epochs.len();
    source
        .filters
        .fields
        .retain(|field| *field != neural_stream_memory_ir_query_core::query::Field::Content);
    source.authority.allowed_fields = source.filters.fields.clone();
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("missing source field")
        ),
        "Unavailable"
    );
    assert_eq!(host.query_epochs.len(), scans_before);
    Ok(())
}

// Pins candidate-family and candidate-status checks before canonical byte access.
#[test]
fn inspection_refuses_wrong_family_or_status_before_content_read() -> super::fixture::TestResult<()>
{
    for (family, status) in [
        (
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim),
            None,
        ),
        (
            None,
            Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Active),
        ),
    ] {
        let (mut host, mut node, source, policy, artifact) = committed_fixture()?;
        host.candidate_family_override = family;
        host.candidate_status_override = status;
        if family.is_some() {
            node.filters.families = vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
            ];
        }
        if status.is_some() {
            node.filters.statuses =
                vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active];
        }
        assert_eq!(
            format!(
                "{:?}",
                inspect_candidate(&mut host, node, source, policy, &artifact)
                    .expect_err("wrong candidate metadata")
            ),
            "Unavailable"
        );
        assert_eq!(host.content_reads, 0);
    }
    Ok(())
}

// Pins refusal when a public candidate record hides restricted source lineage.
#[test]
fn inspection_refuses_candidate_below_effective_sensitivity() -> super::fixture::TestResult<()> {
    let (mut host, node, mut source, policy, artifact) = committed_fixture()?;
    for record in &mut host.source_records {
        record.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    }
    host.candidate_sensitivity_override =
        Some(neural_stream_memory_ir_contracts_core::Sensitivity::Restricted);
    source.filters.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.authority.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let source_reads = host.source_reads;
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("candidate sensitivity understates source lineage")
        ),
        "Unavailable"
    );
    assert_eq!(
        host.admission_audit
            .last()
            .map(|decision| decision.effective_sensitivity),
        Some(neural_stream_memory_ir_contracts_core::Sensitivity::Restricted)
    );
    assert_eq!(host.content_reads, 1);
    assert_eq!(host.source_reads, source_reads);
    Ok(())
}

// Pins the first exact graph recheck before canonical candidate bytes are read.
#[test]
fn initial_inspection_graph_failure_is_unavailable() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = committed_fixture()?;
    host.graph_missing_before_content_read = true;
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("initial graph check")
        ),
        "Unavailable"
    );
    assert_eq!(host.content_reads, 0);
    Ok(())
}

// A node whose admission cannot be observed is audited as an unavailable
// observation, not as an authority denial, before any content is read.
#[test]
fn unobserved_node_is_audited_as_unavailable() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = committed_fixture()?;
    let content = host.canonical[0].1.content_identity();
    let audits = host.admission_audit.len();
    let content_reads = host.content_reads;
    host.fail_node_observation_at_source_read_count = Some(host.source_reads);
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("unobserved node")
        ),
        "Unavailable"
    );
    assert_eq!(
        host.admission_audit[audits..],
        [neural_stream_memory_ir_core::summary_zoom::admission::Decision {
            visibility:
                neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable,
            exclusions: vec![
                neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
                    content,
                    reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::ObservationUnavailable,
                },
            ],
            effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        }]
    );
    assert_eq!(host.content_reads, content_reads);
    Ok(())
}

// A node whose reviewed policy cannot be looked up, at its recorded epoch or
// currently, is audited as an unavailable observation, as a failed
// observation is, before any content is read.
#[test]
fn node_policy_lookup_failure_is_audited_as_unavailable() -> super::fixture::TestResult<()> {
    for snapshot in [
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
            super::super::support::epoch(22),
        ),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
    ] {
        let (mut host, node, source, policy, artifact) = committed_fixture()?;
        let content = host.canonical[0].1.content_identity();
        let audits = host.admission_audit.len();
        let content_reads = host.content_reads;
        host.fail_policy_identity_for = Some((artifact.as_str().to_string(), snapshot));
        assert_eq!(
            format!(
                "{:?}",
                inspect_candidate(&mut host, node, source, policy, &artifact)
                    .expect_err("node policy lookup failure")
            ),
            "Unavailable"
        );
        assert_eq!(
            host.admission_audit[audits..],
            [unavailable_observation(content)]
        );
        assert_eq!(host.content_reads, content_reads);
    }
    Ok(())
}

// A descendant whose reviewed policy cannot be looked up, at its recorded
// epoch or currently, is audited as an unavailable observation of that
// descendant after the node itself was admitted (the node-only check's own
// audit comes first).
#[test]
fn descendant_policy_lookup_failure_is_audited_as_unavailable() -> super::fixture::TestResult<()> {
    for snapshot in [
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
            super::super::support::epoch(2),
        ),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
    ] {
        let (mut host, node, source, policy, artifact) = committed_fixture()?;
        let descendant = host.canonical_sources[0][0].clone();
        let audits = host.admission_audit.len();
        host.fail_policy_identity_for =
            Some((descendant.artifact_id.as_str().to_string(), snapshot));
        assert_eq!(
            format!(
                "{:?}",
                inspect_candidate(&mut host, node, source, policy, &artifact)
                    .expect_err("descendant policy lookup failure")
            ),
            "Unavailable"
        );
        assert_eq!(
            host.admission_audit[audits..],
            [
                neural_stream_memory_ir_core::summary_zoom::admission::Decision {
                    visibility:
                        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available,
                    exclusions: Vec::new(),
                    effective_sensitivity:
                        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                },
                unavailable_observation(descendant.content_identity),
            ]
        );
    }
    Ok(())
}

fn unavailable_observation(
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_core::summary_zoom::admission::Decision {
    neural_stream_memory_ir_core::summary_zoom::admission::Decision {
        visibility: neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable,
        exclusions: vec![
            neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
                content,
                reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::ObservationUnavailable,
            },
        ],
        effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    }
}

// Pins fresh node authority after reading the original child source spans.
#[test]
fn inspection_rechecks_node_authority_after_source_reads() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = committed_fixture()?;
    host.fail_node_observation_at_source_read_count = Some(host.source_reads.saturating_add(2));
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("node authority recheck")
        ),
        "Unavailable"
    );
    assert_eq!(host.source_reads, 4);
    Ok(())
}

// Pins a second exact candidate graph check after source spans are freshly read.
#[test]
fn final_inspection_graph_failure_is_unavailable() -> super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = committed_fixture()?;
    host.graph_missing_at_source_read_count = Some(host.source_reads.saturating_add(2));
    assert_eq!(
        format!(
            "{:?}",
            inspect_candidate(&mut host, node, source, policy, &artifact)
                .expect_err("final candidate graph check")
        ),
        "Unavailable"
    );
    assert_eq!(host.source_reads, 4);
    Ok(())
}

// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn readback_requires_fresh_authority_and_all_original_source_bytes()
-> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    let artifact = request.command.artifact_id.clone();
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admission")?;
    let mut read = source.clone();
    read.epoch = super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    read.authority.can_read = false;
    let denied_authority = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read.clone(),
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &artifact,
    );
    assert_eq!(
        format!("{:?}", denied_authority.expect_err("read authority denied")),
        "Unavailable"
    );
    assert_eq!(host.content_reads, 0);
    read.authority.can_read = true;
    host.source_bytes[0].push(1);
    let changed_source = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &artifact,
    );
    assert_eq!(
        format!("{:?}", changed_source.expect_err("changed source bytes")),
        "Unavailable"
    );
    assert_eq!(host.content_reads, 1);
    Ok(())
}

// Pins a coarse refusal, not a panic, when the stored manifest's bytes panic
// the pinned packed decoder.
#[test]
fn inspect_refuses_stored_manifest_that_panics_the_decoder() -> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    let artifact = request.command.artifact_id.clone();
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admission")?;
    let mut read = source.clone();
    read.epoch = super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    host.read_manifest_override = Some(vec![
        0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
    ]);
    let rejected = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &artifact,
    );
    assert_eq!(
        format!("{:?}", rejected.expect_err("decoder-panicking manifest")),
        "Unavailable"
    );
    assert_eq!(host.content_reads, 1);
    Ok(())
}

// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn inspect_rejects_rehashed_stored_manifest_with_missing_child() -> super::fixture::TestResult<()> {
    let (mut host, request, source, policy, candidate) = super::fixture::sample()?;
    let artifact = request.command.artifact_id.clone();
    neural_stream_memory_ir_shell::summary_zoom::admit(
        &mut host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    )
    .map_err(|_| "admission")?;
    let mut read = source.clone();
    read.epoch = super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    let mut forged = candidate;
    forged.children.pop();
    host.read_manifest_override = Some(
        neural_stream_memory_ir_shell::summary_zoom::canonical_manifest(&forged)
            .map_err(|_| "forged canonical manifest")?,
    );
    let rejected = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &artifact,
    );
    assert_eq!(
        format!(
            "{:?}",
            rejected.expect_err("missing child in readback manifest")
        ),
        "Unavailable"
    );
    assert_eq!(host.content_reads, 1);
    Ok(())
}
