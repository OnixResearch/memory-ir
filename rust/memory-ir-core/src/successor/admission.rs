/// Admit one immutable replacement against authenticated external context.
/// The returned proposal is not a successful evaluation or promotion permit.
// r[impl memory_compiler_successor.artifact]
// r[impl memory_compiler_successor.surfaces]
// r[impl memory_compiler_successor.boundary]
pub fn admit(
    draft: super::Draft,
    context: &super::Context,
) -> Result<super::Candidate, super::Error> {
    identities(&draft)?;
    parent_and_lineage(&draft, context)?;
    inventory(&draft, context)?;
    obligations(&draft, context)?;
    debug_assert_ne!(draft.compiler.identity, context.parent.identity);
    debug_assert_eq!(draft.rollback.target, context.snapshot);
    Ok(super::Candidate(draft))
}

fn identities(draft: &super::Draft) -> Result<(), super::Error> {
    super::validation::compiler(draft.compiler)?;
    super::validation::snapshot(draft.snapshot)?;
    super::validation::snapshot(draft.rollback.target)?;
    for identity in [
        draft.identity,
        draft.parent.content_identity(),
        draft.mutation.before,
        draft.mutation.after,
        draft.mutation.operation,
        draft.mutation.expected_effect,
        draft.rollback.identity.content_identity(),
        draft.rollback.required_test,
    ] {
        super::validation::required(identity)?;
    }
    debug_assert_ne!(draft.identity.digest_bytes(), [0; 32]);
    debug_assert_ne!(draft.mutation.operation.digest_bytes(), [0; 32]);
    Ok(())
}

fn parent_and_lineage(draft: &super::Draft, context: &super::Context) -> Result<(), super::Error> {
    super::validation::context(context)?;
    if draft.parent != context.parent.identity {
        return Err(super::Error::ParentMismatch);
    }
    if draft.compiler.identity == context.parent.identity {
        return Err(super::Error::InPlaceMutation);
    }
    // The candidate artifact names new bytes: not its own compiler, as
    // `Draft::identity` documents, nor an existing artifact: any compiler in
    // its lineage (the parent it replaces is the last) or the parent snapshot.
    if draft.identity == draft.compiler.identity.content_identity() {
        return Err(super::Error::SurfaceMismatch);
    }
    let is_existing = draft.identity == context.snapshot.identity.content_identity()
        || context
            .lineage
            .iter()
            .any(|ancestor| ancestor.content_identity() == draft.identity);
    if is_existing {
        return Err(super::Error::InPlaceMutation);
    }
    if draft.snapshot.identity == context.snapshot.identity {
        return Err(super::Error::InPlaceMutation);
    }
    if draft.lineage != context.lineage || draft.lineage.contains(&draft.compiler.identity) {
        return Err(super::Error::LineageMismatch);
    }
    if draft.snapshot.compiler != draft.compiler.identity {
        return Err(super::Error::SurfaceMismatch);
    }
    if draft.snapshot.inventory == context.snapshot.inventory {
        return Err(super::Error::InPlaceMutation);
    }
    if draft.snapshot.roots != context.snapshot.roots {
        return Err(super::Error::OuterBoundaryChanged);
    }
    if draft.snapshot.repository_epoch != context.snapshot.repository_epoch {
        return Err(super::Error::OuterBoundaryChanged);
    }
    debug_assert_eq!(draft.lineage, context.lineage);
    debug_assert_eq!(draft.snapshot.roots, context.snapshot.roots);
    Ok(())
}

fn inventory(draft: &super::Draft, context: &super::Context) -> Result<(), super::Error> {
    let selected = draft.mutation.surface.index();
    if selected >= context.parent.components.len() {
        return Err(super::Error::SurfaceMismatch);
    }
    if draft.mutation.before != context.parent.components[selected] {
        return Err(super::Error::SurfaceMismatch);
    }
    if draft.mutation.after == draft.mutation.before {
        return Err(super::Error::SurfaceMismatch);
    }
    for surface in super::Surface::ALL {
        let index = surface.index();
        let expected = if index == selected {
            draft.mutation.after
        } else {
            context.parent.components[index]
        };
        if draft.compiler.components[index] != expected {
            return Err(super::Error::SurfaceMismatch);
        }
    }
    debug_assert_ne!(draft.mutation.before, draft.mutation.after);
    debug_assert_eq!(draft.compiler.components[selected], draft.mutation.after);
    Ok(())
}

fn obligations(draft: &super::Draft, context: &super::Context) -> Result<(), super::Error> {
    super::validation::references(&draft.mutation.sources)?;
    super::validation::references(&draft.mutation.evaluations)?;
    if draft
        .mutation
        .sources
        .iter()
        .any(|source| !context.sources.contains(source))
    {
        return Err(super::Error::SourceNotAdmitted);
    }
    if draft.mutation.evaluations != context.evaluations {
        return Err(super::Error::EvaluationMismatch);
    }
    if draft.rollback.required_test != context.rollback_test {
        return Err(super::Error::EvaluationMismatch);
    }
    if draft.rollback.target != context.snapshot {
        return Err(super::Error::RollbackMismatch);
    }
    debug_assert_eq!(draft.mutation.evaluations, context.evaluations);
    debug_assert_eq!(draft.rollback.target, context.snapshot);
    Ok(())
}
