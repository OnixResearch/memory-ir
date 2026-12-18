pub(super) fn run(
    parent: &super::super::lineage::Bound,
    candidate: &super::super::lineage::Bound,
    execution: &mut super::super::execution::Evaluator,
    store: &super::super::artifacts::Store,
) -> Result<super::Rows, super::super::Error> {
    let mut rows = Vec::with_capacity(12);
    rows.push(super::record(
        "hidden-final-before-close",
        &execution.selected(3).err(),
        &Some(super::super::Error::Domain(
            neural_stream_memory_ir_core::successor::Error::AccessDenied,
        )),
    ));
    rows.push(super::record(
        "benchmark-key-injection",
        &super::super::decode_program(&[0, 0, 1, 42]).err(),
        &Some(super::super::Error::Binding),
    ));
    rows.push(super::record(
        "unsupported-grammar",
        &super::super::decode_program(&[255, 0]).err(),
        &Some(super::super::Error::Domain(
            neural_stream_memory_ir_core::successor::Error::SurfaceMismatch,
        )),
    ));
    rows.push(super::record(
        "missing-random-input",
        &neural_stream_memory_ir_core::successor::study::propose(parent.program, None).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::InvalidPlan),
    ));
    rows.extend(super::replay::run(parent.program, execution)?);
    rows.push(super::record(
        "overlapping-merge",
        &neural_stream_memory_ir_core::successor::study::merge(
            parent.program,
            candidate.program,
            candidate.program,
        )
        .err(),
        &Some(neural_stream_memory_ir_core::successor::Error::MergeConflict),
    ));
    rows.push(super::record(
        "exact-isolated-rollback",
        &rollback(parent, candidate, store)?,
        &true,
    ));
    rows.extend(trace_views()?);
    debug_assert!(rows.len() >= 10);
    debug_assert!(!execution.are_portfolios_closed);
    Ok(rows)
}

fn rollback(
    parent: &super::super::lineage::Bound,
    candidate: &super::super::lineage::Bound,
    store: &super::super::artifacts::Store,
) -> Result<bool, super::super::Error> {
    let admitted = candidate
        .admitted
        .as_ref()
        .ok_or(super::super::Error::Binding)?;
    let target = admitted
        .bindings()
        .rollback
        .target
        .identity
        .content_identity();
    let bytes = store
        .entries
        .get(&super::super::artifacts::hex(target))
        .ok_or(super::super::Error::Binding)?;
    if super::super::artifacts::hash(bytes) != target {
        return Err(super::super::Error::Binding);
    }
    let restored = *store
        .snapshots
        .get(&super::super::artifacts::hex(target))
        .ok_or(super::super::Error::Binding)?;
    let mut active = (candidate.snapshot.identity, candidate.program);
    let before = active;
    // The isolated controller restores the stored executable data, not only a pointer label.
    active = (admitted.bindings().rollback.target.identity, restored);
    let input = neural_stream_memory_ir_core::successor::study::task(0, 1)?.input;
    let output = neural_stream_memory_ir_core::successor::study::compile(active.1, &input)?;
    let expected = neural_stream_memory_ir_core::successor::study::compile(parent.program, &input)?;
    debug_assert_ne!(before, active);
    debug_assert_eq!(active.0, parent.snapshot.identity);
    Ok(active.1 == parent.program && output == expected)
}

fn trace_views() -> Result<super::Rows, super::super::Error> {
    let spans = [neural_stream_memory_ir_core::successor::study::Span {
        evidence: super::super::artifacts::named("secret-span-control"),
        disclosure: neural_stream_memory_ir_core::successor::study::Disclosure::Credential,
        raw: b"credential=CONTROL-ONLY-NOT-A-REAL-KEY".to_vec(),
        parent_count: 1,
        candidate_count: 999,
    }];
    let view = neural_stream_memory_ir_core::successor::study::trace_view(
        &spans,
        true,
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(1),
    )?;
    debug_assert_eq!(view.len(), 1);
    debug_assert_eq!(view[0].evidence, spans[0].evidence);
    Ok(vec![
        super::record(
            "credential-span-redacted-linked",
            &(view[0].counters.is_none() && view[0].evidence == spans[0].evidence),
            &true,
        ),
        super::record(
            "unauthorized-trace-denied",
            &neural_stream_memory_ir_core::successor::study::trace_view(
                &spans,
                false,
                neural_stream_memory_ir_contracts_core::ItemCount::from_items(1),
            )
            .err(),
            &Some(neural_stream_memory_ir_core::successor::Error::AccessDenied),
        ),
    ])
}
