fn denied_facts(
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, &'static str> {
    let facts = neural_stream_memory_ir_core::summary_zoom::admission::Facts {
        content,
        principal: super::super::support::id(3),
        authority: super::super::support::id(70),
        policy: super::super::support::id(73),
        observed_at: 100,
        authority_until: 200,
        authorized: false,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        scopes: vec![super::super::support::scope()?],
        derive_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        derive_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        expose_purpose: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
        retention: neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
        valid_time: super::super::support::time(),
        recorded_at: 10,
        record_until: None,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        dependencies_valid: true,
        conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
    };
    // Keep the authority-denial case independent of absent content or retention.
    debug_assert_ne!(facts.content.digest_bytes(), [0; 32]);
    debug_assert_eq!(
        facts.retention,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained
    );
    Ok(facts)
}

#[test]
fn denied_bounds_never_scan_or_read() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let mut denied = super::bounds();
    denied.context_tokens = 0;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, denied),
        Err(
            neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Plan(
                neural_stream_memory_ir_core::summary_zoom::coverage::Error::Bounds
            )
        )
    ));
    assert_eq!(host.source_reads, 0);
    assert!(host.query_epochs.is_empty());
    Ok(())
}

// A failed audit of an unavailable observation must fail the coverage operation.
#[test]
fn failed_observation_audit_propagates_before_source_bytes() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.admission_observation_sequences.push((
        host.source_records[0].artifact_id.as_str().to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
            request.query.epoch,
        ),
        Vec::new(),
        0,
    ));
    host.admission_audit_failure = true;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
            &mut host,
            request,
            super::bounds()
        ),
        Err(neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Audit)
    ));
    assert_eq!(host.admission_audit_calls, 2);
    assert_eq!(host.source_reads, 0);
    Ok(())
}

// A source whose admission cannot be observed is audited as an unavailable
// observation, the core's reason for a fact that could not be obtained, and
// never as an authority denial; nothing is read.
#[test]
fn failed_source_observation_is_audited_as_unavailable() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let content = host.source_records[0].content_identity;
    host.admission_observation_sequences.push((
        host.source_records[0].artifact_id.as_str().to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
            request.query.epoch,
        ),
        Vec::new(),
        0,
    ));
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "coverage with an unobserved source")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    let unavailable = neural_stream_memory_ir_core::summary_zoom::admission::Decision {
        visibility: neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable,
        exclusions: vec![
            neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
                content,
                reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::ObservationUnavailable,
            },
        ],
        effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    };
    // The failed observation's own audit, then the source check's audit.
    assert_eq!(host.admission_audit, [unavailable.clone(), unavailable]);
    assert_eq!(host.source_reads, 0);
    Ok(())
}

#[test]
fn revoked_withdrawn_conflicted_source_never_reaches_bytes_or_model()
-> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let facts = denied_facts(host.source_records[0].content_identity)?;
    host.admission_overrides.push((
        "source-a".to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        facts,
    ));
    let revoked = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request.clone(),
        super::bounds(),
    )
    .map_err(|_| "revoked coverage")?;
    assert_eq!(
        revoked.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 0);
    host.admission_overrides[0].2.authorized = true;
    host.admission_overrides[0].2.retention =
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
    let withdrawn = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request.clone(),
        super::bounds(),
    )
    .map_err(|_| "withdrawn coverage")?;
    assert_eq!(
        withdrawn.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 0);
    host.admission_overrides[0].2.retention =
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained;
    host.admission_overrides[0].2.conflict =
        neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Unresolved {
            conflict: super::super::support::id(99),
        };
    let conflict = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "conflict coverage")?;
    assert_eq!(
        conflict.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 0);
    assert!(host.model_inputs.is_empty());
    Ok(())
}

fn assert_two_unresolved_sources(
    host: &mut super::super::ingestion_support::TestHost,
    request: neural_stream_memory_ir_core::summary_zoom::Request,
) -> super::super::support::TestResult {
    let unresolved = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        host,
        request,
        super::bounds(),
    )
    .map_err(|_| "unresolved projection")?;
    assert_eq!(
        unresolved.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    let audit = super::take_audit()?;
    assert!(audit.nodes.is_empty());
    assert_eq!(audit.exclusions.len(), 2);
    for name in ["source-a", "source-b"] {
        assert!(audit.exclusions.iter().any(|entry| {
            entry.artifact.as_str() == name
                && entry.reason
                    == neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Unavailable
        }));
    }
    assert_eq!(host.source_reads, 0);
    assert!(host.model_inputs.is_empty());
    Ok(())
}

#[test]
fn two_unresolved_claims_remain_separate_when_one_is_resolved() -> super::super::support::TestResult
{
    super::AUDIT.with(|slot| slot.borrow_mut().clear());
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let identities = [
        host.source_records[0].content_identity,
        host.source_records[1].content_identity,
    ];
    assert_ne!(identities[0], identities[1]);
    for (name, content) in [("source-a", identities[0]), ("source-b", identities[1])] {
        let mut facts = denied_facts(content)?;
        facts.authorized = true;
        facts.conflict =
            neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Unresolved {
                conflict: super::super::support::id(99),
            };
        host.admission_overrides.push((
            name.to_string(),
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
            facts,
        ));
    }
    assert_two_unresolved_sources(&mut host, request.clone())?;
    host.admission_overrides[0].2.conflict =
        neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Resolved {
            conflict: super::super::support::id(99),
            resolution: super::super::support::id(98),
        };
    let resolved = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "partially resolved projection")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        nodes, roots, ..
    } = resolved.view
    else {
        return Err("one admitted raw source");
    };
    assert_eq!(roots, [0]);
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        nodes[0].leaf.as_ref().ok_or("raw survivor")?.source,
        identities[0]
    );
    let audit = super::take_audit()?;
    assert_eq!(audit.exclusions.len(), 1);
    assert_eq!(audit.exclusions[0].artifact.as_str(), "source-b");
    assert_eq!(host.source_reads, 1);
    assert!(host.model_inputs.is_empty());
    Ok(())
}
