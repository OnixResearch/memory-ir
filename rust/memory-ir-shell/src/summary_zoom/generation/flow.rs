//! Generation, admission, and fresh exposure after observed publication.

mod inference;

/// Query exact bound sources, render once, invoke a tool-free model, then admit
/// only through accepted derived-summary lineage and atomic repository commit.
/// `node` is a separately authorized candidate query at the planned published
/// epoch; post-commit exposure uses its authoritative canonical readback.
pub fn generate<Host>(
    host: &mut Host,
    request: super::Request,
) -> Result<super::Outcome, super::super::lineage::Error>
where
    Host: super::ModelPort
        + super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    match generate_checked(host, request, None) {
        Err(super::super::lineage::Error::Unavailable) => Ok(super::Outcome::Unavailable),
        Err(super::super::lineage::Error::Lineage(
            neural_stream_memory_ir_core::summary_zoom::Failure::Children
            | neural_stream_memory_ir_core::summary_zoom::Failure::Source,
        ))
        | Err(super::super::lineage::Error::Content)
        | Err(super::super::lineage::Error::Query(_)) => Ok(super::Outcome::Unavailable),
        result => result,
    }
}

/// Admit exact two-child model input after fresh node, descendant, and
/// authoritative source observations, including generation-bearing children.
pub fn generate_bound<Host>(
    host: &mut Host,
    request: super::BoundRequest,
) -> Result<super::Outcome, super::super::lineage::Error>
where
    Host: super::ModelPort
        + super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let super::BoundRequest {
        request,
        inputs,
        source_artifacts,
    } = request;
    super::bound::check_protocol(&request.invocation)?;
    if inputs.len() != 2 {
        return Err(super::super::lineage::Error::Binding);
    }
    match generate_checked(host, request, Some((inputs, source_artifacts))) {
        Err(super::super::lineage::Error::Unavailable) => Ok(super::Outcome::Unavailable),
        result => result,
    }
}

fn bind_record(
    repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    prepared: super::input::Prepared,
    invocation: super::Invocation,
    output: Vec<u8>,
) -> neural_stream_memory_ir_core::summary_zoom::generation::Record {
    neural_stream_memory_ir_core::summary_zoom::generation::Record {
        repository_parent,
        input_manifest: super::super::lineage::codec::digest(&prepared.input_manifest_bytes),
        input_manifest_bytes: prepared.input_manifest_bytes,
        input_children: prepared.input_children,
        raw_order: prepared.raw_order,
        raw_artifacts: prepared.raw_artifacts,
        template_identity: prepared.template_identity,
        template: invocation.template,
        input_identity: super::super::lineage::codec::digest(&prepared.rendered_input),
        rendered_input: prepared.rendered_input,
        model_revision: invocation.model_revision,
        decoding: invocation.decoding,
        output_identity: super::super::lineage::codec::digest(&output),
        output,
    }
}

fn exposure_check<Host>(
    host: &mut Host,
    source: super::super::lineage::SourceSelection,
    node: super::super::lineage::SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    node_artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<(), super::super::lineage::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let observed = if let Some(generation) = candidate
        .generation
        .as_ref()
        .filter(|generation| !generation.input_children.is_empty())
    {
        let plan =
            neural_stream_memory_ir_query_core::query::plan(source.request.clone(), source.policy)
                .map_err(|error| super::super::lineage::Error::Query(error.into()))?;
        let page =
            crate::query::flow::execute_plan(host, &plan, crate::query::Source::Authoritative)
                .map_err(super::super::lineage::Error::Query)?
                .page;
        let selected =
            super::super::lineage::source::select_bound_records(&page, &generation.raw_artifacts)?;
        debug_assert!(page.complete);
        debug_assert_eq!(selected.len(), generation.raw_artifacts.len());
        super::super::lineage::inspection::inspect_child(
            host,
            node,
            source,
            node_artifact,
            super::super::lineage::inspection::ExpectedChild {
                leaves: &candidate.leaves,
                records: &selected,
                spans: None,
            },
        )?
    } else {
        super::super::lineage::inspect(host, node.request, node.policy, source, node_artifact)?
    };
    if &observed == candidate {
        Ok(())
    } else {
        Err(super::super::lineage::Error::Unavailable)
    }
}

fn input_policy<'a>(
    invocation: &'a super::Invocation,
    node_artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    intent: &super::AdmissionIntent,
) -> super::input::SourcePolicy<'a> {
    super::input::SourcePolicy {
        template: &invocation.template,
        node_artifact,
        repository_parent: intent.context.repository_parent,
        is_declared_restricted: matches!(
            intent.sensitivity,
            crate::ingestion::DecodedSensitivity::Restricted
                | crate::ingestion::DecodedSensitivity::SecretDetected { .. }
        ),
    }
}

fn bind_admission(
    candidate: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    request: &crate::ingestion::AdmissionRequest,
    repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), super::super::lineage::Error> {
    candidate.content = request.command.content_identity;
    super::verify_record(
        candidate,
        candidate
            .generation
            .as_ref()
            .ok_or(super::super::lineage::Error::Binding)?,
    )?;
    debug_assert_eq!(
        candidate
            .generation
            .as_ref()
            .map(|record| record.repository_parent),
        Some(repository_parent)
    );
    debug_assert_eq!(candidate.content, request.command.content_identity);
    Ok(())
}

fn generate_checked<Host>(
    host: &mut Host,
    request: super::Request,
    inputs: Option<(
        Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
        Vec<String>,
    )>,
) -> Result<super::Outcome, super::super::lineage::Error>
where
    Host: super::ModelPort
        + super::super::admission::AdmissionPort
        + super::super::lineage::SourcePort
        + super::super::lineage::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let super::Request {
        source,
        node,
        mut candidate,
        invocation,
        intent,
    } = request;
    let repository_parent = intent.context.repository_parent;
    super::admission::validate_intent(&intent, repository_parent, &candidate)?;
    super::admission::validate_references(&candidate)?;
    super::validate_invocation(&candidate, &invocation, repository_parent)?;
    debug_assert_eq!(candidate.policy, intent.policy.policy_identity);
    let node_artifact =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(&intent.artifact_id)
            .map_err(|_| super::super::lineage::Error::Binding)?;
    let published_epoch = intent.repository.new_epoch_identity;
    if node.request.epoch != published_epoch {
        return Err(super::super::lineage::Error::Binding);
    }
    debug_assert_eq!(node.request.epoch, published_epoch);
    let (prepared, output) = inference::infer_checked(
        host,
        inference::ModelCall {
            source: &source,
            node: &node,
            candidate: &candidate,
            invocation: &invocation,
            policy: input_policy(&invocation, &node_artifact, &intent),
            inputs,
        },
    )?;
    let model_revision = invocation.model_revision;
    candidate.generation = Some(bind_record(repository_parent, prepared, invocation, output));
    candidate.manifest = super::super::lineage::codec::digest(
        &super::super::lineage::canonical_manifest(&candidate)?,
    );
    let request = super::admission::prepare(intent, &candidate, model_revision)?;
    bind_admission(&mut candidate, &request, repository_parent)?;
    let outcome = if candidate
        .generation
        .as_ref()
        .is_some_and(|record| !record.input_children.is_empty())
    {
        super::super::lineage::flow::admit_bound(host, request, source.clone(), &node, &candidate)?
    } else {
        super::super::lineage::admit(
            host,
            request,
            source.clone(),
            &candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        )?
    };
    match outcome {
        crate::ingestion::AdmissionOutcome::Observed(receipt)
            if receipt.persisted
                && receipt.status == crate::ingestion::AdmissionStatus::Published =>
        {
            if exposure_check(host, source, node, &candidate, &node_artifact).is_err() {
                return Ok(super::Outcome::Unavailable);
            }
            Ok(super::Outcome::Published {
                candidate: Box::new(candidate),
                receipt,
            })
        }
        other => Ok(super::Outcome::NotPublished(other)),
    }
}

#[cfg(test)]
mod tests {
    fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn intent(sensitivity: crate::ingestion::DecodedSensitivity) -> super::super::AdmissionIntent {
        let identity = identity(1);
        let epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity);
        super::super::AdmissionIntent {
            artifact_id: "generated-test".to_string(),
            admission_nonce: [2; 32],
            idempotency_nonce: [3; 32],
            authenticated: true,
            authentication_digest: Some([4; 32]),
            valid_from: Some(10),
            valid_until: Some(20),
            captured_at: Some(10),
            recorded_at: Some(10),
            temporal_digest: [5; 32],
            sensitivity,
            context: crate::ingestion::AdmissionContext {
                authority: neural_stream_memory_ir_core::admission::AuthorityFacts {
                    decision_identity: identity,
                    allowed_roles: vec![
                        neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
                    ],
                    can_admit: true,
                    can_persist: true,
                    observed_at: 10,
                    valid_until: 20,
                },
                repository_parent: epoch,
                policy_identity: identity,
                prior_admissions: Vec::new(),
            },
            policy: neural_stream_memory_ir_core::admission::Policy {
                policy_identity: identity,
                max_provenance: 2,
                max_prior_admissions: 1,
                max_input_age_seconds: 10,
                max_future_skew_seconds: 10,
                quarantine_restricted: false,
                allow_redacted: false,
            },
            repository: super::super::RepositoryIntent {
                transaction_identity:
                    neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                        identity,
                    ),
                request_identity:
                    neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
                        identity,
                    ),
                new_epoch_identity: epoch,
                next_artifact_set_identity: identity,
                next_graph_identity: identity,
                next_status_set_identity: identity,
                event_identity: identity,
                authority: neural_stream_memory_ir_store_core::store::AuthorityFacts {
                    decision_identity: identity,
                    can_commit: true,
                    can_publish: true,
                    can_rollback: false,
                    observed_at: 10,
                    valid_until: 20,
                },
                current_time: 10,
                policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy {
                    policy_identity: identity,
                    max_artifact_writes: 1,
                    max_edge_changes: 2,
                    max_status_changes: 1,
                    max_events: 1,
                    max_retained_epochs: 2,
                    max_artifacts: 4,
                    max_prior_outcomes: 1,
                },
            },
            inbound_adapter: "test-adapter".to_string(),
        }
    }

    fn invocation() -> super::super::Invocation {
        super::super::Invocation {
            template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
                framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
                prefix: Vec::new(),
                separator: Vec::new(),
                suffix: Vec::new(),
            },
            model_revision: identity(6),
            decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
                max_output_tokens: 96,
                temperature_ppm: 700_000,
                top_p_ppm: 800_000,
                top_k: 20,
                seed: 11,
            },
        }
    }

    // Declared restrictions and detected secrets both mark protected sources.
    #[test]
    fn declared_restricted_and_detected_secret_sensitivity_are_preserved() {
        let node_artifact =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse("generated-test")
                .expect("fixed test artifact");
        let invocation = invocation();
        for sensitivity in [
            crate::ingestion::DecodedSensitivity::Restricted,
            crate::ingestion::DecodedSensitivity::SecretDetected {
                detector_digest: [7; 32],
            },
        ] {
            let policy = super::input_policy(&invocation, &node_artifact, &intent(sensitivity));
            assert!(policy.is_declared_restricted);
        }
        for sensitivity in [
            crate::ingestion::DecodedSensitivity::Public,
            crate::ingestion::DecodedSensitivity::Redacted {
                source_content_digest: [8; 32],
                redaction_digest: [9; 32],
                information_loss: true,
            },
        ] {
            let policy = super::input_policy(&invocation, &node_artifact, &intent(sensitivity));
            assert!(!policy.is_declared_restricted);
        }
    }
}
