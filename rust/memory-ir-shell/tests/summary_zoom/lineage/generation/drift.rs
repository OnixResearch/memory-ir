fn versions(
    host: &super::super::super::ingestion_support::TestHost,
) -> Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Version> {
    host.source_records
        .iter()
        .map(|record| neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: record.artifact_id.clone(),
            content: record.content_identity,
            status: record.status,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
        })
        .chain(host.canonical.iter().map(|(_, write)| {
            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: write.artifact_id().clone(),
                content: write.content_identity(),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
                kind:
                    neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
            }
        }))
        .collect()
}

fn retract(
    host: &mut super::super::super::ingestion_support::TestHost,
) -> Result<(), &'static str> {
    let mut current = versions(host);
    current
        .first_mut()
        .ok_or("nonempty fixture source versions")?
        .status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    host.graph_versions = Some(current);
    Ok(())
}

fn supersede(
    host: &mut super::super::super::ingestion_support::TestHost,
) -> Result<(), &'static str> {
    let mut current = versions(host);
    let target = current
        .first()
        .ok_or("nonempty fixture source versions")?
        .artifact
        .clone();
    debug_assert!(current.first().is_some_and(|version| version.kind
        == neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source));
    let successor = neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-successor")
        .map_err(|_| "fixed fixture identity")?;
    host.graph_edges
        .push(neural_stream_memory_ir_planner_core::DependencyEdge {
            source: successor.clone(),
            target,
            relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
            provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
        });
    current.push(
        neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: successor,
            content: super::super::super::support::id(99),
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
        },
    );
    debug_assert_eq!(
        current.last().map(|version| &version.artifact),
        host.graph_edges.last().map(|edge| &edge.source)
    );
    host.graph_versions = Some(current);
    Ok(())
}

fn poison_source_bytes(
    host: &mut super::super::super::ingestion_support::TestHost,
) -> Result<(), &'static str> {
    let byte = host
        .source_bytes
        .first_mut()
        .and_then(|source| source.first_mut())
        .ok_or("nonempty fixture source")?;
    *byte ^= 1;
    Ok(())
}

#[test]
fn postcommit_changes_hide_generated_candidate_without_repeating_publication()
-> Result<(), &'static str> {
    for drift in [
        supersede
            as fn(
                &mut super::super::super::ingestion_support::TestHost,
            ) -> Result<(), &'static str>,
        retract,
        poison_source_bytes,
    ] {
        let (mut host, _, source, policy, candidate) = super::super::fixture::sample()?;
        host.model_output = b"untrusted model summary".to_vec();
        host.post_commit_hook = Some(drift);
        let outcome = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::generation::Request {
                source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                    request: source.clone(),
                    policy,
                },
                node: super::super::helpers::node_selection(&source, policy, 22),
                candidate,
                invocation: super::super::helpers::invocation(super::super::helpers::template()),
                intent: super::super::helpers::intent_for(
                    "generated-a",
                    super::super::super::support::epoch(2),
                    22,
                )?,
            },
        )
        .map_err(|_| "postcommit drift must have a coarse response")?;
        assert!(matches!(
            outcome,
            neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable
        ));
        assert_eq!(host.atomic_calls, 1);
        assert_eq!(host.canonical.len(), 1);
        assert_eq!(host.repository_receipts.len(), 1);
        assert_eq!(host.admission_receipts.len(), 1);
        assert!(host.admission_receipts[0].persisted);
        assert_eq!(
            host.admission_receipts[0].status,
            neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published
        );
        assert!(host.admission_overrides.is_empty());
    }
    Ok(())
}
