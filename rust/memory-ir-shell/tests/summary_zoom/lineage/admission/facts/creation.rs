use super::*;

mod cases;

fn denied_with_changed_fact(
    name: &str,
    phase: neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
    change: fn(&mut neural_stream_memory_ir_core::summary_zoom::admission::Facts),
) -> Result<Host, &'static str> {
    let (mut host, request, source, policy, candidate) = super::super::super::fixture::sample()?;
    assert!(host.admission_audit.is_empty());
    assert!(candidate.generation.is_none());
    override_fact(&mut host, name, phase, change)?;
    denied_creation(&mut host, request, source, policy, &candidate)?;
    Ok(host)
}

// r[verify query_extraction.behavior.fixture]
#[test]
fn descendant_and_node_restrictions_stop_before_source_bytes() -> TestResult {
    let epoch = super::super::super::super::support::epoch(2);
    let current = neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current;
    let recorded =
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(epoch);
    let prospective =
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(epoch);
    for &(name, phase, change) in &cases::CASES {
        let phase = if let cases::Phase::Current = phase {
            current
        } else if let cases::Phase::Recorded = phase {
            recorded
        } else if let cases::Phase::Prospective = phase {
            prospective
        } else {
            return Err("unknown negative fact phase");
        };
        let host = denied_with_changed_fact(name, phase, change)?;
        assert!(host.canonical.is_empty());
        assert_eq!(
            host.admission_audit
                .last()
                .map(|decision| decision.visibility),
            Some(neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable)
        );
    }
    Ok(())
}

#[test]
fn authorized_restricted_child_cannot_be_persisted_as_public_parent() -> TestResult {
    let (mut host, request, mut source, policy, candidate) =
        super::super::super::fixture::sample()?;
    host.source_records[0].sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.filters.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.authority.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    override_fact(
        &mut host,
        "derived-note",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(source.epoch),
        |fact| {
            fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        },
    )?;
    override_fact(
        &mut host,
        "derived-note",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        |fact| {
            fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        },
    )?;
    for (name, _, facts) in &mut host.admission_overrides {
        if name == "derived-note" {
            facts.content = candidate.content;
        }
    }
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
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    assert!(host.canonical.is_empty());
    assert_eq!(
        host.admission_audit
            .last()
            .map(|decision| decision.visibility),
        Some(neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable)
    );
    assert_eq!(
        host.admission_audit
            .last()
            .and_then(|decision| decision.exclusions.first())
            .map(|exclusion| (exclusion.content, exclusion.reason)),
        Some((
            candidate.content,
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Sensitivity
        ))
    );
    Ok(())
}

#[test]
fn direct_admit_hides_filtered_page_and_restricted_descendant_equally() -> TestResult {
    for is_filtered in [true, false] {
        let (mut host, request, source, policy, candidate) =
            super::super::super::fixture::sample()?;
        if is_filtered {
            host.source_records[0].sensitivity =
                neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        } else {
            override_fact(
                &mut host,
                "source-a",
                neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
                |fact| {
                    fact.sensitivity =
                        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
                },
            )?;
        }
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
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
        ));
        assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    }
    Ok(())
}

#[test]
fn after_epoch_record_cannot_be_admitted_by_newer_current_authority() -> TestResult {
    let (mut host, request, mut source, policy, candidate) =
        super::super::super::fixture::sample()?;
    source.authority.observed_at = 109;
    override_fact(
        &mut host,
        "source-a",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(source.epoch),
        |fact| {
            fact.recorded_at = 105;
        },
    )?;
    assert_eq!(
        host.epoch_record_time(source.epoch)
            .map_err(|_| "epoch receipt")?,
        100
    );
    denied_creation(&mut host, request, source, policy, &candidate)?;
    assert!(host.admission_audit.last().is_some_and(|decision| {
        decision.exclusions.iter().any(|exclusion| {
            exclusion.reason == neural_stream_memory_ir_core::summary_zoom::admission::Reason::Time
        })
    }));
    Ok(())
}

#[test]
fn missing_or_future_epoch_receipt_blocks_before_source_reads() -> TestResult {
    for is_missing in [true, false] {
        let (mut host, request, source, policy, candidate) =
            super::super::super::fixture::sample()?;
        host.missing_epoch_receipt = is_missing;
        host.mismatched_epoch_receipt = !is_missing;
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
        assert!(matches!(
            result,
            Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
        ));
        assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    }
    Ok(())
}

#[test]
fn prospective_node_is_not_an_observed_historical_artifact() -> TestResult {
    let (mut host, _, source, _, candidate) = super::super::super::fixture::sample()?;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("derived-note")
        .map_err(|_| "artifact")?;
    let target = neural_stream_memory_ir_shell::summary_zoom::admission::Target {
        artifact: &artifact,
        content: candidate.content,
        is_node: true,
    };
    assert!(
        host.observe(
            target,
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
                source.epoch
            ),
            source.principal_identity
        )
        .is_err()
    );
    assert!(
        host.observe(
            target,
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(
                source.epoch
            ),
            source.principal_identity
        )
        .is_ok()
    );
    assert!(host.canonical.is_empty());
    Ok(())
}

#[test]
fn withdrawal_during_source_verification_blocks_commit() -> TestResult {
    let (mut host, request, source, policy, candidate) = super::super::super::fixture::sample()?;
    host.withdraw_after_source_read = true;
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
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert!(host.source_reads > 0);
    assert_eq!(host.atomic_calls, 0);
    assert!(host.canonical.is_empty());
    Ok(())
}
