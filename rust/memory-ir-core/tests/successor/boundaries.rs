// r[verify memory_compiler_successor.boundary]
#[test]
fn every_outer_root_denies_both_candidate_access_modes(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let candidate = neural_stream_memory_ir_core::successor::admit(
        crate::fixtures::draft(),
        &crate::fixtures::context(),
    )?;
    for root in neural_stream_memory_ir_core::successor::TrustRoot::ALL {
        for access in [
            neural_stream_memory_ir_core::successor::Access::Read,
            neural_stream_memory_ir_core::successor::Access::Write,
        ] {
            assert_eq!(
                neural_stream_memory_ir_core::successor::check_access(
                    &candidate,
                    neural_stream_memory_ir_core::successor::Resource::Outer(root),
                    access
                ),
                Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
            );
        }
    }
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            neural_stream_memory_ir_core::successor::Resource::SealedCandidate,
            neural_stream_memory_ir_core::successor::Access::Write
        ),
        Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            neural_stream_memory_ir_core::successor::Resource::ActiveCompiler,
            neural_stream_memory_ir_core::successor::Access::Read
        ),
        Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            neural_stream_memory_ir_core::successor::Resource::ActiveCompiler,
            neural_stream_memory_ir_core::successor::Access::Write
        ),
        Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
    );
    Ok(())
}

#[test]
fn only_the_declared_candidate_surface_is_writable(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let candidate = neural_stream_memory_ir_core::successor::admit(
        crate::fixtures::draft(),
        &crate::fixtures::context(),
    )?;
    for surface in neural_stream_memory_ir_core::successor::Surface::ALL {
        let resource =
            neural_stream_memory_ir_core::successor::Resource::CandidateComponent(surface);
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(
                &candidate,
                resource,
                neural_stream_memory_ir_core::successor::Access::Read
            ),
            Ok(())
        );
        let expected = if surface == neural_stream_memory_ir_core::successor::Surface::Proposal {
            Ok(())
        } else {
            Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
        };
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(
                &candidate,
                resource,
                neural_stream_memory_ir_core::successor::Access::Write
            ),
            expected
        );
    }
    for resource in [
        neural_stream_memory_ir_core::successor::Resource::ParentCompilerView,
        neural_stream_memory_ir_core::successor::Resource::PublicEvidenceView,
        neural_stream_memory_ir_core::successor::Resource::RedactedTraceView,
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(
                &candidate,
                resource,
                neural_stream_memory_ir_core::successor::Access::Read
            ),
            Ok(())
        );
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(
                &candidate,
                resource,
                neural_stream_memory_ir_core::successor::Access::Write
            ),
            Err(neural_stream_memory_ir_core::successor::Error::AccessDenied)
        );
    }
    Ok(())
}

#[test]
fn missing_or_replaced_outer_roots_and_epoch_are_rejected() {
    let context = crate::fixtures::context();
    let fields: [fn(
        &mut neural_stream_memory_ir_core::successor::TrustRoots,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    ); 7] = [
        |roots, value| roots.goals = value,
        |roots, value| roots.evaluator = value,
        |roots, value| roots.hidden_tasks = value,
        |roots, value| roots.budget = value,
        |roots, value| roots.authority = value,
        |roots, value| roots.signing = value,
        |roots, value| roots.promotion = value,
    ];
    for change in fields {
        let mut draft = crate::fixtures::draft();
        change(&mut draft.snapshot.roots, crate::fixtures::id(0));
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
        );
        let mut draft = crate::fixtures::draft();
        change(&mut draft.snapshot.roots, crate::fixtures::id(99));
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::OuterBoundaryChanged)
        );
    }
    let mut draft = crate::fixtures::draft();
    draft.snapshot.repository_epoch = crate::fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::OuterBoundaryChanged)
    );
}

#[test]
fn false_cyclic_or_truncated_lineage_never_admits() {
    let context = crate::fixtures::context();
    for lineage in [
        vec![],
        vec![context.parent.identity],
        vec![context.parent.identity; 2],
    ] {
        let mut draft = crate::fixtures::draft();
        draft.lineage = lineage;
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::LineageMismatch)
        );
    }
    let mut draft = crate::fixtures::draft();
    draft.compiler.identity = context.lineage[0];
    draft.snapshot.compiler = draft.compiler.identity;
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::LineageMismatch)
    );
    let mut context = context;
    context.lineage = vec![context.parent.identity; 2];
    let mut draft = crate::fixtures::draft();
    draft.lineage = context.lineage.clone();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::LineageMismatch)
    );
}

#[test]
fn exact_ancestor_ceiling_admits_but_one_more_fails() {
    let mut context = crate::fixtures::context();
    context.lineage = (1..8).map(crate::fixtures::compiler_id).collect();
    context.lineage.push(context.parent.identity);
    let mut draft = crate::fixtures::draft();
    draft.lineage = context.lineage.clone();
    assert_eq!(
        draft.lineage.len(),
        neural_stream_memory_ir_core::successor::MAX_ANCESTORS
    );
    assert!(neural_stream_memory_ir_core::successor::admit(draft.clone(), &context).is_ok());
    context.lineage.insert(0, crate::fixtures::compiler_id(8));
    draft.lineage = context.lineage.clone();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
}

// r[verify memory_compiler_successor.artifact]
#[test]
fn rollback_requires_the_complete_exact_parent_snapshot() {
    let context = crate::fixtures::context();
    let mutations: [fn(&mut neural_stream_memory_ir_core::successor::Snapshot); 6] = [
        |target| target.identity = crate::fixtures::snapshot_id(99),
        |target| target.compiler = crate::fixtures::compiler_id(99),
        |target| target.repository_epoch = crate::fixtures::id(99),
        |target| target.inventory = crate::fixtures::id(99),
        |target| target.roots.evaluator = crate::fixtures::id(99),
        |target| target.roots.signing = crate::fixtures::id(99),
    ];
    for mutation in mutations {
        let mut draft = crate::fixtures::draft();
        mutation(&mut draft.rollback.target);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::RollbackMismatch)
        );
    }
    assert_eq!(crate::fixtures::draft().rollback.target, context.snapshot);
}

#[test]
fn malformed_external_context_is_not_an_admission_shortcut() {
    let mut context = crate::fixtures::context();
    context.snapshot.compiler = crate::fixtures::compiler_id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidContext)
    );
    let mut context = crate::fixtures::context();
    context.evaluations.clear();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
    let mut context = crate::fixtures::context();
    context.sources[0] = crate::fixtures::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}
