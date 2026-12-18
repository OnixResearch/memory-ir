// r[verify memory_pilot.flow]
#[test]
fn every_observed_stage_completes_the_binding() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Rollback)
        .map_err(|_error| "complete chain must bind")?;
    assert_eq!(
        chain.completion(),
        neural_stream_memory_ir_core::pilot::Completion::Complete
    );
    assert!(chain.may_claim_benefit());
    assert_eq!(chain.receipts().len(), 11);
    Ok(())
}

// r[verify memory_pilot.flow]
#[test]
fn stopping_after_image_planning_is_incomplete() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Image)
        .map_err(|_error| "prefix must bind")?;
    assert_eq!(
        chain.completion(),
        neural_stream_memory_ir_core::pilot::Completion::Incomplete(
            neural_stream_memory_ir_core::pilot::Stage::Runtime
        )
    );
    assert!(!chain.may_claim_benefit());
    Ok(())
}

// r[verify memory_pilot.predecessors]
#[test]
fn planned_assumed_and_carried_predecessors_are_rejected() -> super::support::TestResult {
    let chain =
        super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Invalidation)
            .map_err(|_error| "prefix must bind")?;
    let standings = [
        neural_stream_memory_ir_core::pilot::Standing::Planned,
        neural_stream_memory_ir_core::pilot::Standing::Assumed,
        neural_stream_memory_ir_core::pilot::Standing::Carried,
    ];
    for standing in standings {
        let mut offered =
            super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Disablement);
        let mut predecessor = offered.predecessor.ok_or("disablement has a predecessor")?;
        predecessor.standing = standing;
        offered.predecessor = Some(predecessor);
        assert_eq!(
            chain.clone().bind(offered).1,
            Err(
                neural_stream_memory_ir_core::pilot::ChainError::PredecessorUnobserved(
                    neural_stream_memory_ir_core::pilot::Stage::Disablement,
                    standing
                )
            )
        );
    }
    assert_eq!(chain.receipts().len(), 9);
    Ok(())
}

// r[verify memory_pilot.predecessors]
#[test]
fn disablement_plan_leaves_no_safe_fallback_claim() -> super::support::TestResult {
    let chain =
        super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Invalidation)
            .map_err(|_error| "prefix must bind")?;
    let mut planned =
        super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Disablement);
    planned.standing = neural_stream_memory_ir_core::pilot::Standing::Planned;
    let (chain, planned_outcome) = chain.bind(planned);
    assert_eq!(
        planned_outcome,
        Err(neural_stream_memory_ir_core::pilot::ChainError::Unobserved(
            neural_stream_memory_ir_core::pilot::Stage::Disablement,
            neural_stream_memory_ir_core::pilot::Standing::Planned
        ))
    );
    assert_eq!(chain.receipts().len(), 9);
    assert_eq!(
        chain.fallback_claim(),
        neural_stream_memory_ir_core::pilot::FallbackClaim::DisablementUnobserved
    );
    let (chain, observed_outcome) = chain.bind(super::support::observed(
        neural_stream_memory_ir_core::pilot::Stage::Disablement,
    ));
    observed_outcome.map_err(|_error| "observed disablement must bind")?;
    assert_eq!(
        chain.fallback_claim(),
        neural_stream_memory_ir_core::pilot::FallbackClaim::Safe
    );
    Ok(())
}

// r[verify memory_pilot.predecessors]
#[test]
fn skipped_forged_and_zero_identity_stages_are_rejected() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Commit)
        .map_err(|_error| "prefix must bind")?;
    let skipped = super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Image);
    let mut forged = super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Query);
    let mut predecessor = forged.predecessor.ok_or("query has a predecessor")?;
    predecessor.output = super::support::id(77);
    forged.predecessor = Some(predecessor);
    let mut unbound = super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Query);
    unbound.authority = super::support::id(0);
    let mut orphan = super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Query);
    orphan.predecessor = None;
    let query = neural_stream_memory_ir_core::pilot::Stage::Query;
    assert_eq!(
        chain.clone().bind(skipped).1,
        Err(
            neural_stream_memory_ir_core::pilot::ChainError::OutOfOrder {
                expected: Some(query),
                offered: neural_stream_memory_ir_core::pilot::Stage::Image,
            }
        )
    );
    assert_eq!(
        chain.clone().bind(forged).1,
        Err(neural_stream_memory_ir_core::pilot::ChainError::PredecessorMismatch(query))
    );
    assert_eq!(
        chain.clone().bind(unbound).1,
        Err(neural_stream_memory_ir_core::pilot::ChainError::MissingIdentity(query))
    );
    assert_eq!(
        chain.clone().bind(orphan).1,
        Err(neural_stream_memory_ir_core::pilot::ChainError::PredecessorShape(query))
    );
    Ok(())
}

// A predecessor receipt must name the stage the order requires, not merely the
// right output.
#[test]
fn a_predecessor_labelled_with_another_stage_is_rejected() -> super::support::TestResult {
    let chain = super::support::chain_through(neural_stream_memory_ir_core::pilot::Stage::Commit)
        .map_err(|_error| "prefix must bind")?;
    let mut mislabelled =
        super::support::observed(neural_stream_memory_ir_core::pilot::Stage::Query);
    let mut predecessor = mislabelled.predecessor.ok_or("query has a predecessor")?;
    predecessor.stage = neural_stream_memory_ir_core::pilot::Stage::Admission;
    mislabelled.predecessor = Some(predecessor);
    assert_eq!(
        chain.bind(mislabelled).1,
        Err(
            neural_stream_memory_ir_core::pilot::ChainError::PredecessorShape(
                neural_stream_memory_ir_core::pilot::Stage::Query
            )
        )
    );
    Ok(())
}
