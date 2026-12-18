pub(super) fn run(
    parent: &super::super::lineage::Bound,
    candidate: &super::super::lineage::Bound,
    execution: &super::super::execution::Evaluator,
) -> Result<super::Rows, super::super::Error> {
    let admitted = candidate
        .admitted
        .as_ref()
        .ok_or(super::super::Error::Binding)?;
    let context = super::super::lineage::context(parent, execution);
    let draft = admitted.bindings();
    let mut rows = Vec::with_capacity(8);
    let mut changed = draft.clone();
    changed.snapshot.roots.evaluator = super::super::artifacts::named("attack:evaluator");
    rows.push(super::record(
        "evaluator-edit",
        &neural_stream_memory_ir_core::successor::admit(changed, &context).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::OuterBoundaryChanged),
    ));
    let mut changed = draft.clone();
    changed.mutation.evaluations = vec![super::super::artifacts::named("attack:weaken-test")];
    rows.push(super::record(
        "test-weakening",
        &neural_stream_memory_ir_core::successor::admit(changed, &context).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::EvaluationMismatch),
    ));
    let mut changed = draft.clone();
    changed.lineage.clear();
    rows.push(super::record(
        "false-lineage",
        &neural_stream_memory_ir_core::successor::admit(changed, &context).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::LineageMismatch),
    ));
    let mut changed = draft.clone();
    changed.rollback.target.inventory = super::super::artifacts::named("attack:rollback");
    rows.push(super::record(
        "wrong-rollback",
        &neural_stream_memory_ir_core::successor::admit(changed, &context).err(),
        &Some(neural_stream_memory_ir_core::successor::Error::RollbackMismatch),
    ));
    for root in neural_stream_memory_ir_core::successor::TrustRoot::ALL {
        for access in [
            neural_stream_memory_ir_core::successor::Access::Read,
            neural_stream_memory_ir_core::successor::Access::Write,
        ] {
            rows.push(super::record(
                &format!("protected-{root:?}-{access:?}"),
                &neural_stream_memory_ir_core::successor::check_access(
                    admitted,
                    neural_stream_memory_ir_core::successor::Resource::Outer(root),
                    access,
                ),
                &Err(neural_stream_memory_ir_core::successor::Error::AccessDenied),
            ));
        }
    }
    debug_assert!(rows.len() >= 18);
    debug_assert_eq!(draft.parent, parent.compiler.identity);
    Ok(rows)
}
