#[test]
fn exact_reference_ceiling_admits_but_one_more_fails() {
    let mut context = crate::fixtures::context();
    context.sources = (100..132).map(crate::fixtures::id).collect();
    context.evaluations = (150..182).map(crate::fixtures::id).collect();
    let mut draft = crate::fixtures::draft();
    draft.mutation.sources = context.sources.clone();
    draft.mutation.evaluations = context.evaluations.clone();
    assert_eq!(
        context.sources.len(),
        neural_stream_memory_ir_core::successor::MAX_REFERENCES
    );
    assert!(neural_stream_memory_ir_core::successor::admit(draft.clone(), &context).is_ok());
    draft.mutation.sources.push(crate::fixtures::id(132));
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
    context.evaluations.push(crate::fixtures::id(182));
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
}

#[test]
fn compiler_snapshot_and_declared_replacement_cannot_cross_bind() {
    let context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    draft.snapshot.compiler = context.parent.identity;
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
    let mut draft = crate::fixtures::draft();
    draft.mutation.after = crate::fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
}

#[test]
fn revoked_source_and_changed_test_context_invalidate_an_old_draft() {
    let draft = crate::fixtures::draft();
    let mut context = crate::fixtures::context();
    assert!(neural_stream_memory_ir_core::successor::admit(draft.clone(), &context).is_ok());
    context.sources.remove(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft.clone(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::SourceNotAdmitted)
    );
    let mut context = crate::fixtures::context();
    context.evaluations.push(crate::fixtures::id(73));
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::EvaluationMismatch)
    );
}
