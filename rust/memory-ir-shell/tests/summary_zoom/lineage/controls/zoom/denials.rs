use super::*;

// r[verify summary_zoom.zoom.permission_expires_between_pages]
#[test]
fn expired_and_wrong_principal_cannot_resume() -> super::super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    let cursor = first_cursor(&mut host, &node, &source, policy, &artifact)?;
    let mut expired = source.clone();
    expired.current_time = Some(200);
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(
                node.clone(),
                expired,
                policy,
                &artifact,
                Some(cursor.clone())
            )
        )
        .map_err(|_| "audit expiry")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    let mut wrong_principal = source.clone();
    wrong_principal.principal_identity = super::super::super::support::id(18);
    wrong_principal.authority.principal_identity = wrong_principal.principal_identity;
    let mut other_node = node;
    other_node.principal_identity = wrong_principal.principal_identity;
    other_node.authority.principal_identity = wrong_principal.principal_identity;
    assert_eq!(
        neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(other_node, wrong_principal, policy, &artifact, Some(cursor))
        )
        .map_err(|_| "audit principal")?,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    Ok(())
}

// r[verify summary_zoom.zoom.authorized_source_zoom]
#[test]
fn failed_restricted_audit_never_returns_page_or_continuation()
-> super::super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    host.atomic_fails = true;
    let before_reads = host.source_reads;
    let denied = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        request(node, source, policy, &artifact, None),
    );
    assert!(matches!(
        denied,
        Err(neural_stream_memory_ir_shell::summary_zoom::zoom::Error::Audit)
    ));
    assert_eq!(host.source_reads, before_reads.saturating_add(2));
    Ok(())
}

// r[verify summary_zoom.zoom.permission_expires_between_pages]
// r[verify summary_zoom.admission.historical_scope_was_narrower]
#[test]
fn revoked_current_retention_and_narrower_recorded_scope_deny_page_two()
-> super::super::fixture::TestResult<()> {
    for is_current in [true, false] {
        let (mut host, node, source, policy, artifact) = published()?;
        let first = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(node.clone(), source.clone(), policy, &artifact, None),
        )
        .map_err(|_| "audit page one")?;
        let neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page {
            continuation: Some(cursor),
            ..
        } = first
        else {
            return Err("page one cursor");
        };
        let target = neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-b")
            .map_err(|_| "target")?;
        let content = host
            .source_records
            .iter()
            .find(|record| record.artifact_id == target)
            .ok_or("source-b")?
            .content_identity;
        let snapshot = if is_current {
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current
        } else {
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(source.epoch)
        };
        let mut facts = host
            .observe(
                neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                    artifact: &target,
                    content,
                    is_node: false,
                },
                snapshot,
                source.principal_identity,
            )
            .map_err(|_| "observed source facts")?;
        if is_current {
            facts.retention =
                neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
        } else {
            facts.scopes.clear();
        }
        host.admission_overrides
            .push(("source-b".to_string(), snapshot, facts));
        let before_reads = host.source_reads;
        let second = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
            &mut host,
            request(node, source, policy, &artifact, Some(cursor)),
        )
        .map_err(|_| "audit page two")?;
        assert_eq!(
            second,
            neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
        );
        assert_eq!(host.source_reads, before_reads);
        assert!(
            host.admission_audit
                .last()
                .is_some_and(|audit| !audit.exclusions.is_empty())
        );
    }
    Ok(())
}

// r[verify summary_zoom.coverage.hidden_source_count_is_not_disclosed]
#[test]
fn absent_and_hidden_sources_share_coarse_response() -> super::super::fixture::TestResult<()> {
    let (mut missing, node, source, policy, artifact) = published()?;
    let mut hidden = super::super::fixture::sample()?.0;
    hidden.canonical = missing.canonical.clone();
    hidden.canonical_sources = missing.canonical_sources.clone();
    hidden.admission_receipts = missing.admission_receipts.clone();
    hidden.repository_receipts = missing.repository_receipts.clone();
    missing.canonical.clear();
    missing.canonical_sources.clear();
    let absent = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut missing,
        request(node.clone(), source.clone(), policy, &artifact, None),
    )
    .map_err(|_| "audit absent")?;
    let target = neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-a")
        .map_err(|_| "hidden target")?;
    let content = hidden
        .source_records
        .iter()
        .find(|record| record.artifact_id == target)
        .ok_or("source-a")?
        .content_identity;
    let mut facts = hidden
        .observe(
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact: &target,
                content,
                is_node: false,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
            source.principal_identity,
        )
        .map_err(|_| "base hidden facts")?;
    facts.retention = neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
    hidden.admission_overrides.push((
        "source-a".to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        facts,
    ));
    let withheld = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut hidden,
        request(node, source, policy, &artifact, None),
    )
    .map_err(|_| "audit hidden")?;
    assert_eq!(
        absent,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(absent, withheld);
    assert_eq!(missing.source_reads, 2);
    assert_eq!(hidden.source_reads, 0);
    assert!(
        hidden
            .admission_audit
            .last()
            .is_some_and(|audit| !audit.exclusions.is_empty())
    );
    Ok(())
}

// A denied candidate node stops before consulting any descendant facts.
#[test]
fn unavailable_node_admission_does_not_observe_descendants() -> super::super::fixture::TestResult<()>
{
    let (mut host, node, source, policy, artifact) = published()?;
    let content = host.canonical[0].1.content_identity();
    let available = host
        .observe(
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact: &artifact,
                content,
                is_node: true,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(node.epoch),
            node.principal_identity,
        )
        .map_err(|_| "base node facts")?;
    let mut denied = available.clone();
    denied.authorized = false;
    host.admission_observation_sequences.push((
        artifact.as_str().to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(node.epoch),
        vec![available, denied],
        0,
    ));
    let descendant = host.source_records[0].clone();
    let descendant_facts = host
        .observe(
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact: &descendant.artifact_id,
                content: descendant.content_identity,
                is_node: false,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(
                source.epoch,
            ),
            node.principal_identity,
        )
        .map_err(|_| "base descendant facts")?;
    host.admission_observation_sequences.push((
        descendant.artifact_id.as_str().to_string(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(source.epoch),
        vec![descendant_facts],
        0,
    ));
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        request(node, source, policy, &artifact, None),
    )
    .map_err(|_| "coarse node denial")?;
    assert_eq!(
        response,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.admission_observation_sequences[0].3, 2);
    assert_eq!(host.admission_observation_sequences[1].3, 0);
    Ok(())
}

// A failed available-node audit suppresses the candidate result.
#[test]
fn failed_available_node_audit_suppresses_candidate() -> super::super::fixture::TestResult<()> {
    let (mut host, node, source, policy, artifact) = published()?;
    host.admission_audit_failure = true;
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        request(node, source, policy, &artifact, None),
    );
    assert!(matches!(
        response,
        Ok(neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable)
    ));
    assert_eq!(host.admission_audit_calls, 3);
    Ok(())
}
