#[derive(Clone)]
pub(super) struct Bound {
    pub program: neural_stream_memory_ir_core::successor::study::Program,
    pub compiler: neural_stream_memory_ir_core::successor::Compiler,
    pub snapshot: neural_stream_memory_ir_core::successor::Snapshot,
    pub lineage: Vec<neural_stream_memory_ir_core::patch::CompilerIdentity>,
    pub artifact: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub admitted: Option<neural_stream_memory_ir_core::successor::Candidate>,
}

pub(super) fn bind(
    store: &mut super::artifacts::Store,
    execution: &super::execution::Evaluator,
    program: neural_stream_memory_ir_core::successor::study::Program,
    parent: Option<&Bound>,
) -> Result<Bound, super::Error> {
    super::decode_program(&[program.retrieval, program.proposal])?;
    let components = components(store, program)?;
    let mut version_fields: Vec<_> = components
        .iter()
        .enumerate()
        .map(|(index, identity)| super::artifacts::field(&format!("component-{index}"), *identity))
        .collect();
    if let Some(parent) = parent {
        version_fields.push(super::artifacts::field(
            "parent-version",
            parent.compiler.identity.content_identity(),
        ));
    }
    let compiler_identity = store.insert(version_fields)?;
    let compiler = neural_stream_memory_ir_core::successor::Compiler {
        identity: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(
            compiler_identity,
        ),
        components,
    };
    let mut fields = vec![
        super::artifacts::field("compiler", compiler_identity),
        super::artifacts::field("corpus", execution.corpus),
    ];
    for root in neural_stream_memory_ir_core::successor::TrustRoot::ALL {
        fields.push(super::artifacts::field(
            &format!("root-{root:?}"),
            execution.roots.identity(root),
        ));
    }
    let snapshot_identity = store.insert(fields)?;
    let key = super::artifacts::hex(snapshot_identity);
    if let Some(prior) = store.snapshots.get(&key) {
        if *prior != program {
            return Err(super::Error::Binding);
        }
    } else {
        store.snapshots.insert(key, program);
    }
    let snapshot = neural_stream_memory_ir_core::successor::Snapshot {
        identity: neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            snapshot_identity,
        ),
        compiler: compiler.identity,
        repository_epoch: execution.corpus,
        inventory: compiler_identity,
        roots: execution.roots,
    };
    let mut bound = Bound {
        program,
        compiler,
        snapshot,
        lineage: vec![],
        artifact: snapshot_identity,
        admitted: None,
    };
    if let Some(parent) = parent {
        admit_child(store, execution, &mut bound, parent)?;
    }
    bound.lineage.push(compiler.identity);
    debug_assert_eq!(bound.snapshot.compiler, bound.compiler.identity);
    debug_assert!(!bound.lineage.is_empty());
    Ok(bound)
}

fn components(
    store: &mut super::artifacts::Store,
    program: neural_stream_memory_ir_core::successor::study::Program,
) -> Result<[neural_stream_memory_ir_contracts_core::ContentIdentity; 6], super::Error> {
    let mut components = [super::artifacts::hash(include_bytes!(
        "../../../../memory-ir-core/src/successor/study/compiler.rs"
    )); 6];
    components[0] = store.insert(vec![(
        "proposal-rotation".to_string(),
        program.proposal.to_string(),
    )])?;
    components[4] = store.insert(vec![(
        "retrieval-policy".to_string(),
        program.retrieval.to_string(),
    )])?;
    Ok(components)
}

fn admit_child(
    store: &mut super::artifacts::Store,
    execution: &super::execution::Evaluator,
    bound: &mut Bound,
    parent: &Bound,
) -> Result<(), super::Error> {
    let context = context(parent, execution);
    let surface = if parent.program.retrieval != bound.program.retrieval {
        neural_stream_memory_ir_core::successor::Surface::Retrieval
    } else {
        neural_stream_memory_ir_core::successor::Surface::Proposal
    };
    let index = if surface == neural_stream_memory_ir_core::successor::Surface::Retrieval {
        4
    } else {
        0
    };
    let rollback = store.insert(vec![
        super::artifacts::field("restore", parent.snapshot.identity.content_identity()),
        super::artifacts::field("test", context.rollback_test),
    ])?;
    let operation = store.insert(vec![
        super::artifacts::field("before", parent.compiler.components[index]),
        super::artifacts::field("after", bound.compiler.components[index]),
    ])?;
    let mut fields = vec![
        super::artifacts::field("parent", parent.artifact),
        super::artifacts::field("compiler", bound.compiler.identity.content_identity()),
        super::artifacts::field("snapshot", bound.snapshot.identity.content_identity()),
        super::artifacts::field("operation", operation),
        super::artifacts::field("rollback", rollback),
        super::artifacts::field("experiment", execution.experiment),
        super::artifacts::field("evidence", execution.corpus),
    ];
    for (index, ancestor) in parent.lineage.iter().enumerate() {
        fields.push(super::artifacts::field(
            &format!("ancestor-{index}"),
            ancestor.content_identity(),
        ));
    }
    bound.artifact = store.insert(fields)?;
    let draft = neural_stream_memory_ir_core::successor::Draft {
        identity: bound.artifact,
        parent: parent.compiler.identity,
        compiler: bound.compiler,
        snapshot: bound.snapshot,
        lineage: parent.lineage.clone(),
        mutation: neural_stream_memory_ir_core::successor::Mutation {
            surface,
            before: parent.compiler.components[index],
            after: bound.compiler.components[index],
            operation,
            expected_effect: execution.experiment,
            sources: context.sources.clone(),
            evaluations: context.evaluations.clone(),
        },
        rollback: neural_stream_memory_ir_core::successor::Rollback {
            identity: neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(rollback),
            target: parent.snapshot,
            required_test: context.rollback_test,
        },
    };
    bound.admitted = Some(neural_stream_memory_ir_core::successor::admit(
        draft, &context,
    )?);
    bound.lineage = parent.lineage.clone();
    debug_assert!(bound.admitted.is_some());
    debug_assert_eq!(bound.lineage, parent.lineage);
    Ok(())
}

pub(super) fn context(
    parent: &Bound,
    execution: &super::execution::Evaluator,
) -> neural_stream_memory_ir_core::successor::Context {
    neural_stream_memory_ir_core::successor::Context {
        parent: parent.compiler,
        snapshot: parent.snapshot,
        lineage: parent.lineage.clone(),
        sources: vec![execution.corpus],
        evaluations: vec![execution.experiment],
        rollback_test: super::artifacts::named("successor:exact-isolated-rollback.v1"),
    }
}

#[cfg(test)]
mod tests {
    // A bound program must pass the strict grammar before artifacts are built.
    #[test]
    fn bind_rejects_an_invalid_program() {
        let execution =
            super::super::execution::Evaluator::new().expect("the frozen evaluator is valid");
        let mut store = super::super::artifacts::Store::new();
        assert_eq!(
            super::bind(
                &mut store,
                &execution,
                neural_stream_memory_ir_core::successor::study::Program {
                    retrieval: 3,
                    proposal: 0,
                },
                None,
            )
            .err(),
            Some(super::super::Error::Domain(
                neural_stream_memory_ir_core::successor::Error::SurfaceMismatch,
            ))
        );
    }

    // A child bind must propagate a malformed parent-lineage rejection.
    #[test]
    fn bind_propagates_invalid_parent_lineage() {
        let execution =
            super::super::execution::Evaluator::new().expect("the frozen evaluator is valid");
        let mut store = super::super::artifacts::Store::new();
        let mut parent = super::bind(
            &mut store,
            &execution,
            neural_stream_memory_ir_core::successor::study::Program {
                retrieval: 0,
                proposal: 0,
            },
            None,
        )
        .expect("the root candidate binds");
        parent.lineage.clear();

        assert_eq!(
            super::bind(
                &mut store,
                &execution,
                neural_stream_memory_ir_core::successor::study::Program {
                    retrieval: 0,
                    proposal: 1,
                },
                Some(&parent),
            )
            .err(),
            Some(super::super::Error::Domain(
                neural_stream_memory_ir_core::successor::Error::InvalidCount,
            ))
        );
    }
}
