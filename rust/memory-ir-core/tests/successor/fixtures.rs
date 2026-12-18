pub const fn id(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

pub const fn compiler_id(value: u8) -> neural_stream_memory_ir_core::patch::CompilerIdentity {
    neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(id(value))
}

pub const fn snapshot_id(value: u8) -> neural_stream_memory_ir_core::patch::SnapshotIdentity {
    neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(id(value))
}

pub fn context() -> neural_stream_memory_ir_core::successor::Context {
    let roots = neural_stream_memory_ir_core::successor::TrustRoots {
        goals: id(50),
        evaluator: id(51),
        hidden_tasks: id(52),
        budget: id(53),
        authority: id(54),
        signing: id(55),
        promotion: id(56),
    };
    let parent = neural_stream_memory_ir_core::successor::Compiler {
        identity: compiler_id(10),
        components: [id(11), id(12), id(13), id(14), id(15), id(16)],
    };
    assert_eq!(
        parent.components.len(),
        neural_stream_memory_ir_core::successor::Surface::ALL.len()
    );
    assert_ne!(roots.evaluator, roots.signing);
    neural_stream_memory_ir_core::successor::Context {
        parent,
        snapshot: neural_stream_memory_ir_core::successor::Snapshot {
            identity: snapshot_id(20),
            compiler: parent.identity,
            repository_epoch: id(21),
            inventory: id(22),
            roots,
        },
        lineage: vec![compiler_id(9), parent.identity],
        sources: vec![id(60), id(61)],
        evaluations: vec![id(70), id(71)],
        rollback_test: id(72),
    }
}

pub fn draft() -> neural_stream_memory_ir_core::successor::Draft {
    let context = context();
    let mut compiler = context.parent;
    compiler.identity = compiler_id(30);
    compiler.components[0] = id(31);
    let snapshot = neural_stream_memory_ir_core::successor::Snapshot {
        identity: snapshot_id(40),
        compiler: compiler.identity,
        inventory: id(41),
        ..context.snapshot
    };
    assert_ne!(snapshot.identity, context.snapshot.identity);
    assert_ne!(compiler, context.parent);
    neural_stream_memory_ir_core::successor::Draft {
        identity: id(80),
        parent: context.parent.identity,
        compiler,
        snapshot,
        lineage: context.lineage,
        mutation: neural_stream_memory_ir_core::successor::Mutation {
            surface: neural_stream_memory_ir_core::successor::Surface::Proposal,
            before: context.parent.components[0],
            after: id(31),
            operation: id(81),
            expected_effect: id(82),
            sources: vec![id(60)],
            evaluations: context.evaluations,
        },
        rollback: neural_stream_memory_ir_core::successor::Rollback {
            identity: neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(id(83)),
            target: context.snapshot,
            required_test: context.rollback_test,
        },
    }
}
