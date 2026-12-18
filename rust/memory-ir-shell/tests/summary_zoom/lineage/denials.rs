// r[verify summary_zoom.generation.model_requests_an_additional_source]
#[test]
fn oversize_template_fails_before_model_or_source_reads() -> Result<(), &'static str> {
    let (mut host, _, source, policy, candidate) = super::fixture::sample()?;
    host.model_output = b"not invoked".to_vec();
    let mut oversized = super::helpers::template();
    oversized.prefix = vec![
        b'x';
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
            .saturating_add(1)
    ];
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::generation::generate(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::generation::Request {
                source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                    request: source.clone(),
                    policy
                },
                node: super::helpers::node_selection(&source, policy, 22),
                candidate,
                invocation: super::helpers::invocation(oversized),
                intent: super::helpers::intent_for(
                    "generated-a",
                    super::super::support::epoch(2),
                    22
                )?,
            },
        )
        .is_err()
    );
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

#[test]
fn readback_query_for_other_epoch_cannot_publish_a_candidate() -> Result<(), &'static str> {
    let (mut host, _, source, policy, candidate) = super::fixture::sample()?;
    host.model_output = b"not invoked".to_vec();
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::helpers::node_selection(&source, policy, 23),
            candidate,
            invocation: super::helpers::invocation(super::helpers::template()),
            intent: super::helpers::intent_for("generated-a", super::super::support::epoch(2), 22)?,
        },
    );
    assert!(result.is_err());
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

// r[verify summary_zoom.generation.model_requests_an_additional_source]
#[test]
fn oversized_manifest_fails_before_copying_any_source_span() -> Result<(), &'static str> {
    let (mut host, _, source, policy, mut candidate) = super::fixture::sample()?;
    host.model_output = b"not invoked".to_vec();
    candidate.leaves[0].end_bytes =
        u64::try_from(neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES)
            .map_err(|_| "max bound")?
            .saturating_add(1);
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::generation::generate(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::generation::Request {
                source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                    request: source.clone(),
                    policy
                },
                node: super::helpers::node_selection(&source, policy, 22),
                candidate,
                invocation: super::helpers::invocation(super::helpers::template()),
                intent: super::helpers::intent_for(
                    "generated-a",
                    super::super::support::epoch(2),
                    22
                )?,
            },
        )
        .is_err()
    );
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn failed_atomic_write_never_returns_a_recorded_candidate() -> Result<(), &'static str> {
    let (mut host, _, source, policy, candidate) = super::fixture::sample()?;
    host.model_output = b"untrusted output".to_vec();
    host.atomic_fails = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::helpers::invocation(super::helpers::template()),
            intent: super::helpers::intent_for("generated-a", super::super::support::epoch(2), 22)?,
        },
    )
    .map_err(|_| "attempt")?;
    assert!(matches!(&result,
        neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::NotPublished(
            neural_stream_memory_ir_shell::ingestion::AdmissionOutcome::Observed(receipt)
        ) if !receipt.persisted));
    assert!(host.canonical.is_empty());
    Ok(())
}

// r[verify summary_zoom.generation.model_requests_an_additional_source]
#[test]
fn denied_creation_authority_never_invokes_model() -> Result<(), &'static str> {
    let (mut host, _, source, policy, candidate) = super::fixture::sample()?;
    host.model_output = b"untrusted output".to_vec();
    let mut intent =
        super::helpers::intent_for("generated-a", super::super::support::epoch(2), 22)?;
    intent.context.authority.can_persist = false;
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::generation::generate(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::generation::Request {
                source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                    request: source.clone(),
                    policy
                },
                node: super::helpers::node_selection(&source, policy, 22),
                candidate,
                invocation: super::helpers::invocation(super::helpers::template()),
                intent,
            },
        )
        .is_err()
    );
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}
