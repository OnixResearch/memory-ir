// r[verify memory_compiler_successor.artifact]
// r[verify memory_compiler_successor.surfaces]
#[test]
fn every_single_surface_preserves_the_complete_parent(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let context = crate::fixtures::context();
    let retained = context.clone();
    for (index, surface) in neural_stream_memory_ir_core::successor::Surface::ALL
        .into_iter()
        .enumerate()
    {
        let mut draft = crate::fixtures::draft();
        draft.compiler.components = context.parent.components;
        draft.compiler.components[index] = draft.mutation.after;
        draft.mutation.surface = surface;
        draft.mutation.before = context.parent.components[index];
        let admitted = neural_stream_memory_ir_core::successor::admit(draft.clone(), &context)?;
        assert_eq!(admitted.bindings(), &draft);
        assert_eq!(context, retained);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Ok(admitted)
        );
    }
    Ok(())
}

#[test]
fn hidden_component_changes_and_noops_are_rejected() {
    let context = crate::fixtures::context();
    for index in 1..neural_stream_memory_ir_core::successor::Surface::ALL.len() {
        let mut draft = crate::fixtures::draft();
        draft.compiler.components[index] = crate::fixtures::id(99);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
        );
    }
    let mut draft = crate::fixtures::draft();
    draft.compiler.components[0] = draft.mutation.before;
    draft.mutation.after = draft.mutation.before;
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
    let mut draft = crate::fixtures::draft();
    draft.mutation.before = crate::fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
}

#[test]
fn missing_component_and_artifact_identities_fail_closed() {
    let context = crate::fixtures::context();
    for index in 0..neural_stream_memory_ir_core::successor::Surface::ALL.len() {
        let mut draft = crate::fixtures::draft();
        draft.compiler.components[index] = crate::fixtures::id(0);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
        );
    }
    let mutations: [fn(&mut neural_stream_memory_ir_core::successor::Draft); 4] = [
        |draft| draft.identity = crate::fixtures::id(0),
        |draft| draft.mutation.operation = crate::fixtures::id(0),
        |draft| draft.mutation.expected_effect = crate::fixtures::id(0),
        |draft| draft.snapshot.inventory = crate::fixtures::id(0),
    ];
    for mutation in mutations {
        let mut draft = crate::fixtures::draft();
        mutation(&mut draft);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
        );
    }
}

#[test]
fn changed_parent_or_live_snapshot_never_admits() {
    let context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    draft.parent = crate::fixtures::compiler_id(90);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::ParentMismatch)
    );
    let mutations: [fn(&mut neural_stream_memory_ir_core::successor::Draft); 3] = [
        |draft| draft.compiler.identity = crate::fixtures::compiler_id(10),
        |draft| draft.snapshot.identity = crate::fixtures::snapshot_id(20),
        |draft| draft.snapshot.inventory = crate::fixtures::id(22),
    ];
    for mutation in mutations {
        let mut draft = crate::fixtures::draft();
        mutation(&mut draft);
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::InPlaceMutation)
        );
    }

    // The candidate artifact names new bytes: it is neither an existing
    // artifact (the parent compiler it replaces, an older ancestor, or the
    // parent snapshot) nor its own compiler.
    for existing in [
        context.parent.identity.content_identity(),
        context.lineage[0].content_identity(),
        context.snapshot.identity.content_identity(),
    ] {
        let mut reused = crate::fixtures::draft();
        reused.identity = existing;
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(reused, &context),
            Err(neural_stream_memory_ir_core::successor::Error::InPlaceMutation)
        );
    }
    let mut own = crate::fixtures::draft();
    own.identity = own.compiler.identity.content_identity();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(own, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
}

#[test]
fn source_retraction_duplicates_and_oversized_collections_are_rejected() {
    let context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    draft.mutation.sources = vec![crate::fixtures::id(62)];
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::SourceNotAdmitted)
    );
    for values in [
        vec![],
        vec![
            crate::fixtures::id(60);
            neural_stream_memory_ir_core::successor::MAX_REFERENCES.saturating_add(1)
        ],
    ] {
        let mut draft = crate::fixtures::draft();
        draft.mutation.sources = values;
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
        );
    }
    for values in [
        vec![crate::fixtures::id(60); 2],
        vec![crate::fixtures::id(61), crate::fixtures::id(60)],
    ] {
        let mut draft = crate::fixtures::draft();
        draft.mutation.sources = values;
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::InvalidReferences)
        );
    }
}

#[test]
fn required_evaluations_and_rollback_test_cannot_be_weakened() {
    let context = crate::fixtures::context();
    for evaluations in [
        vec![crate::fixtures::id(70)],
        vec![crate::fixtures::id(69), crate::fixtures::id(71)],
    ] {
        let mut draft = crate::fixtures::draft();
        draft.mutation.evaluations = evaluations;
        assert_eq!(
            neural_stream_memory_ir_core::successor::admit(draft, &context),
            Err(neural_stream_memory_ir_core::successor::Error::EvaluationMismatch)
        );
    }
    let mut draft = crate::fixtures::draft();
    draft.rollback.required_test = crate::fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::EvaluationMismatch)
    );
}

// A context must carry a non-empty bounded lineage.
#[test]
fn an_empty_lineage_is_refused() {
    let mut context = crate::fixtures::context();
    context.lineage.clear();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
}

// The candidate-view policy is an exact table: component reads and writes, view
// reads, and nothing else.
#[test]
fn candidate_view_access_is_an_exact_table(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::{
        admit, Access, Error, Resource, Surface, TrustRoot,
    };

    let candidate = admit(crate::fixtures::draft(), &crate::fixtures::context())?;
    let surface = candidate.bindings().mutation.surface;
    let other = Surface::ALL
        .into_iter()
        .find(|candidate_surface| *candidate_surface != surface)
        .ok_or(Error::SurfaceMismatch)?;

    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            Resource::CandidateComponent(surface),
            Access::Read
        ),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            Resource::CandidateComponent(surface),
            Access::Write
        ),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            Resource::CandidateComponent(other),
            Access::Read
        ),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::check_access(
            &candidate,
            Resource::CandidateComponent(other),
            Access::Write
        ),
        Err(Error::AccessDenied)
    );

    for view in [
        Resource::ParentCompilerView,
        Resource::PublicEvidenceView,
        Resource::RedactedTraceView,
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(&candidate, view, Access::Read),
            Ok(())
        );
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(&candidate, view, Access::Write),
            Err(Error::AccessDenied)
        );
    }
    for sealed in [
        Resource::SealedCandidate,
        Resource::ActiveCompiler,
        Resource::Outer(TrustRoot::Goals),
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(&candidate, sealed, Access::Read),
            Err(Error::AccessDenied)
        );
        assert_eq!(
            neural_stream_memory_ir_core::successor::check_access(
                &candidate,
                sealed,
                Access::Write
            ),
            Err(Error::AccessDenied)
        );
    }
    Ok(())
}

// The lineage must be ordered oldest-first and end at the immediate parent.
#[test]
fn a_lineage_not_ending_at_the_parent_is_refused() {
    let mut context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    let wrong = vec![context.parent.identity, crate::fixtures::compiler_id(9)];
    context.lineage = wrong.clone();
    draft.lineage = wrong;
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::LineageMismatch)
    );
}

// Every identity in the rollback target snapshot must be present.
#[test]
fn rollback_target_snapshot_identities_are_required() {
    let context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    draft.rollback.target.roots.goals = crate::fixtures::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}

// Candidate evaluation references must remain a nonempty bounded collection.
#[test]
fn mutation_evaluation_references_cannot_be_empty() {
    let context = crate::fixtures::context();
    let mut draft = crate::fixtures::draft();
    draft.mutation.evaluations.clear();
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
}

// The authenticated parent compiler identity is required before context checks.
#[test]
fn context_parent_compiler_identity_is_required() {
    let mut context = crate::fixtures::context();
    context.parent.identity = crate::fixtures::compiler_id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}

// Every component in the authenticated parent compiler inventory is required.
#[test]
fn context_parent_compiler_components_are_required() {
    let mut context = crate::fixtures::context();
    context.parent.components[0] = crate::fixtures::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}

// The authenticated parent snapshot must contain every required identity.
#[test]
fn context_snapshot_inventory_identity_is_required() {
    let mut context = crate::fixtures::context();
    context.snapshot.inventory = crate::fixtures::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}

// The external rollback test identity is mandatory even if the draft disagrees.
#[test]
fn context_rollback_test_identity_is_required() {
    let mut context = crate::fixtures::context();
    context.rollback_test = crate::fixtures::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(crate::fixtures::draft(), &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}

// Every retained ancestor, including older lineage entries, needs an identity.
#[test]
fn context_lineage_ancestor_identity_is_required() {
    let mut context = crate::fixtures::context();
    context.lineage[0] = crate::fixtures::compiler_id(0);
    let mut draft = crate::fixtures::draft();
    draft.lineage.clone_from(&context.lineage);
    assert_eq!(
        neural_stream_memory_ir_core::successor::admit(draft, &context),
        Err(neural_stream_memory_ir_core::successor::Error::MissingIdentity)
    );
}
