#[test]
fn malformed_output_program_counts_and_scope_are_not_receipts(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let program = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 2,
        proposal: 0,
    };
    let input = neural_stream_memory_ir_core::successor::study::task(0, 0)?.input;
    let observed =
        neural_stream_memory_ir_core::successor::study::replay(program, &[input], contract())?;
    neural_stream_memory_ir_core::successor::study::complete(&observed)?;
    let mut changed = observed.clone();
    changed.outputs[0].answer = None;
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::complete(&changed),
        Err(neural_stream_memory_ir_core::successor::Error::ReplayMismatch)
    );
    let mut changed = observed.clone();
    changed.program.retrieval = 255;
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::complete(&changed),
        Err(neural_stream_memory_ir_core::successor::Error::SurfaceMismatch)
    );
    let mut changed = observed.clone();
    changed.work.model_calls = 1;
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::compare(&observed, &changed),
        Err(neural_stream_memory_ir_core::successor::Error::ReplayMismatch)
    );
    let mut changed = observed.clone();
    changed.contract.tools = crate::fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::compare(&observed, &changed),
        Err(neural_stream_memory_ir_core::successor::Error::ReplayMismatch)
    );
    Ok(())
}

#[test]
fn empty_budget_and_out_of_cohort_scores_fail_closed(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let program = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 2,
        proposal: 0,
    };
    let input = neural_stream_memory_ir_core::successor::study::task(0, 0)?.input;
    let mut contract = contract();
    contract.call_limit_count = neural_stream_memory_ir_contracts_core::ItemCount::from_items(0);
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::replay(program, &[input], contract),
        Err(neural_stream_memory_ir_core::successor::Error::BudgetExceeded)
    );
    let impossible = neural_stream_memory_ir_core::successor::study::Score {
        tasks: 33,
        memory_correct: 33,
        answer_correct: 33,
    };
    assert!(
        !neural_stream_memory_ir_core::successor::study::preserves_quality(impossible, impossible)
    );
    let valid = neural_stream_memory_ir_core::successor::study::Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    for over in [
        neural_stream_memory_ir_core::successor::study::Score {
            memory_correct: 9,
            ..valid
        },
        neural_stream_memory_ir_core::successor::study::Score {
            answer_correct: 9,
            ..valid
        },
    ] {
        assert!(!neural_stream_memory_ir_core::successor::study::preserves_quality(over, valid));
        assert!(!neural_stream_memory_ir_core::successor::study::preserves_quality(valid, over));
    }
    Ok(())
}

fn contract() -> neural_stream_memory_ir_core::successor::study::Contract {
    neural_stream_memory_ir_core::successor::study::Contract {
        experiment: crate::fixtures::id(1),
        evidence: crate::fixtures::id(2),
        tasks: crate::fixtures::id(3),
        tools: crate::fixtures::id(4),
        mocks: crate::fixtures::id(5),
        roots: crate::fixtures::context().snapshot.roots,
        call_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(32),
        examination_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(128),
    }
}

// An input with no records cannot be replayed, even though the observation that
// would follow from it has zero examinations.
#[test]
fn an_input_without_records_is_refused_before_replay(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let program = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 2,
        proposal: 0,
    };
    let input = neural_stream_memory_ir_core::successor::study::Input {
        key: 0,
        records: Vec::new(),
    };
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::replay(program, &[input], contract()),
        Err(neural_stream_memory_ir_core::successor::Error::InvalidCount)
    );
    Ok(())
}
