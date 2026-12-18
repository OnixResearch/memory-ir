use super::*;

// r[verify summary_zoom.generation.summary_is_regenerated]
#[test]
fn distinct_regeneration_preserves_both_readbacks() -> Result<(), &'static str> {
    let PublishedPair {
        mut host,
        source,
        policy,
        first,
        second,
    } = published_pair()?;
    assert_ne!(first.content, second.content);
    assert_ne!(first.manifest, second.manifest);
    assert_eq!(
        first.generation.as_ref().ok_or("first")?.input_manifest,
        second.generation.as_ref().ok_or("second")?.input_manifest
    );
    assert_eq!(host.canonical.len(), 2);
    assert_eq!(
        super::super::helpers::inspect(
            &mut host,
            source.clone(),
            policy,
            super::super::super::support::epoch(22),
            "generated-a",
        )
        .map_err(|_| "original replay")?,
        *first
    );
    assert_eq!(
        super::super::helpers::inspect(
            &mut host,
            source,
            policy,
            super::super::super::support::epoch(23),
            "generated-b",
        )
        .map_err(|_| "new replay")?,
        *second
    );
    Ok(())
}

// The admission receipt is the only record that a generated candidate was
// published. A failed write returns it with the generation error; once the
// caller records it the candidate reads back, with no second model call.
#[test]
fn unrecorded_generation_receipt_is_returned_for_recording() -> Result<(), &'static str> {
    let (mut host, _, source, policy, candidate) = super::super::fixture::sample()?;
    host.model_output = b"first untrusted summary".to_vec();
    host.fail_admission_receipt = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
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
    );
    let Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Admission(
        neural_stream_memory_ir_shell::ingestion::OperationFailure::ReceiptUnrecorded {
            admission,
            repository: None,
        },
    )) = result
    else {
        return Err("a failed admission receipt must return with the generation error");
    };
    assert_eq!(
        admission.status,
        neural_stream_memory_ir_shell::ingestion::AdmissionStatus::Published
    );
    assert_eq!(
        (
            host.model_inputs.len(),
            host.atomic_calls,
            host.admission_receipts.len()
        ),
        (1, 1, 0)
    );
    assert!(
        super::super::helpers::inspect(
            &mut host,
            source.clone(),
            policy,
            super::super::super::support::epoch(22),
            "generated-a",
        )
        .is_err()
    );
    host.fail_admission_receipt = false;
    neural_stream_memory_ir_shell::ingestion::AdmissionReceiptPort::record_admission_receipt(
        &mut host, &admission,
    )
    .map_err(|_| "the carried admission receipt must record")?;
    let published = super::super::helpers::inspect(
        &mut host,
        source,
        policy,
        super::super::super::support::epoch(22),
        "generated-a",
    )
    .map_err(|_| "the recorded candidate must read back")?;
    assert_eq!(
        published.generation.as_ref().map(|record| &record.output),
        Some(&b"first untrusted summary".to_vec())
    );
    assert_eq!(
        (
            host.model_inputs.len(),
            host.atomic_calls,
            host.admission_receipts.len()
        ),
        (1, 1, 1)
    );
    Ok(())
}

// r[verify summary_zoom.coverage.complete_derived_lineage_is_available]
#[test]
fn generated_published_node_binds_only_exact_authorized_group() -> Result<(), &'static str> {
    let (mut host, _, source, mut policy, candidate) = super::super::fixture::sample()?;
    policy.max_scan_items = 3;
    // Immutable fixture metadata is established before generation and readback.
    for record in &mut host.source_records {
        record.valid_time.until = Some(200);
    }
    host.model_output = b"candidate synthesis, not verified truth".to_vec();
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
    .map_err(|_| "generation admission")?;
    let neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Published {
        candidate: published,
        receipt,
    } = outcome
    else {
        return Err("published candidate");
    };
    assert!(receipt.persisted);
    assert!(published.generation.is_some());
    let bound = coverage::assert_published_binding(&mut host, &source, policy, &published)?;
    coverage::assert_binding_denials(&mut host, source, policy, bound)?;
    Ok(())
}
