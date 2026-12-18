use super::*;

#[test]
fn historical_read_rechecks_current_retention_and_recorded_scope() -> TestResult {
    for is_current in [true, false] {
        let (mut host, request, source, policy, candidate) =
            super::super::super::fixture::sample()?;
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
        .map_err(|_| "baseline admission")?;
        override_fact(
            &mut host,
            "source-b",
            if is_current {
                neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current
            } else {
                neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
                    source.epoch,
                )
            },
            |fact| {
                if is_current {
                    fact.retention =
                        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn
                } else {
                    fact.scopes.clear()
                }
            },
        )?;
        let mut read = source.clone();
        read.epoch = super::super::super::super::support::epoch(22);
        read.filters.families =
            vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
        read.filters.statuses =
            vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
        read.authority.decision_identity = super::super::super::super::support::id(9);
        let before = host.source_reads;
        let outcome = neural_stream_memory_ir_shell::summary_zoom::inspect(
            &mut host,
            read,
            policy,
            neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source,
                policy,
            },
            &artifact,
        );
        assert!(matches!(
            outcome,
            Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
        ));
        assert_eq!(host.source_reads, before);
    }
    Ok(())
}

#[test]
fn legacy_candidate_with_unknown_historical_derived_use_cannot_be_read() -> TestResult {
    let (mut host, request, source, policy, candidate) = super::super::super::fixture::sample()?;
    assert!(candidate.generation.is_none());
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
    .map_err(|_| "baseline legacy admission")?;
    override_fact(
        &mut host,
        "source-b",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(source.epoch),
        |fact| {
            fact.derive_use =
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Unknown;
        },
    )?;
    let mut read = source.clone();
    read.epoch = super::super::super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    let before = host.source_reads;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::inspect(
            &mut host,
            read,
            policy,
            neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source,
                policy
            },
            &artifact
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.source_reads, before);
    Ok(())
}

#[test]
fn restricted_node_and_missing_node_have_the_same_coarse_read_result() -> TestResult {
    let (mut host, request, source, policy, candidate) = super::super::super::fixture::sample()?;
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
    .map_err(|_| "baseline admission")?;
    let mut read = source.clone();
    read.epoch = super::super::super::super::support::epoch(22);
    read.filters.families =
        vec![neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim];
    read.filters.statuses = vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate];
    let absent = neural_stream_memory_ir_contracts_core::ArtifactId::parse("missing")
        .map_err(|_| "missing artifact")?;
    let missing = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read.clone(),
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source.clone(),
            policy,
        },
        &absent,
    );
    override_fact(
        &mut host,
        "derived-note",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        |fact| {
            fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        },
    )?;
    let before = host.content_reads;
    let denied = neural_stream_memory_ir_shell::summary_zoom::inspect(
        &mut host,
        read,
        policy,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        &artifact,
    );
    assert!(matches!(
        missing,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert!(matches!(
        denied,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.content_reads, before);
    assert_eq!(
        host.admission_audit
            .last()
            .and_then(|decision| decision.exclusions.first())
            .map(|item| item.content),
        Some(candidate.content)
    );
    Ok(())
}
