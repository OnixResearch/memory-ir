use super::*;

#[test]
fn plan_does_not_replace_a_fresh_current_observation() -> Fixture {
    let (mut host, node, source, query_policy, artifact) = super::super::super::published()?;
    let record = host.source_records[0].clone();
    let mut input = inventory_facts(&record);
    input.policy.withdraw_on_expiry = true;
    input.dependents = vec![neural_stream_memory_ir_core::retention::Dependent {
        artifact_id: artifact.clone(),
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
        state: neural_stream_memory_ir_core::retention::DependentState::Pending,
    }];
    let facts = prepare(&mut host, &node, query_policy, &artifact, input)?;
    // A pending dependent cannot establish a globally complete inventory.
    assert!(!facts.inventory_complete);
    let mut store = LocationStore::new(&facts);
    store.withdrawal = Withdrawal::Fail;
    let outcome = neural_stream_memory_ir_shell::retention::execute(&mut store, request(facts))
        .map_err(|_| "withdrawal receipt")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("new withdrawal receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::WithdrawalRequired
    );
    assert_eq!(receipt.effects.len(), 1);
    assert!(!receipt.effects[0].is_observed);
    assert_eq!(
        store.source_status(),
        Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Active)
    );
    assert_eq!(store.copies.len(), 1);
    assert!(!receipt.payload_deleted);
    let response = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::super::super::request(node, source, query_policy, &artifact, None),
    )
    .map_err(|_| "failed withdrawal read audit")?;
    assert!(matches!(
        response,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { .. }
    ));
    Ok(())
}

#[test]
fn effect_needs_separate_fresh_current_read_fact() -> Fixture {
    let (mut host, node, source, query_policy, artifact) = super::super::super::published()?;
    let cursor =
        super::super::super::first_cursor(&mut host, &node, &source, query_policy, &artifact)?;
    let record = host.source_records[0].clone();
    let mut input = inventory_facts(&record);
    input.policy.withdraw_on_expiry = true;
    input.dependents = vec![dependent(
        &artifact,
        neural_stream_memory_ir_contracts_core::ArtifactKind::Claim,
    )];
    let facts = prepare(&mut host, &node, query_policy, &artifact, input)?;
    let mut store = LocationStore::new(&facts);
    let outcome = neural_stream_memory_ir_shell::retention::execute(&mut store, request(facts))
        .map_err(|_| "observed eligibility transition")?;
    let neural_stream_memory_ir_shell::retention::Outcome::Observed(receipt) = outcome else {
        return Err("observed withdrawal receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::retention::Status::Withdrawn
    );
    assert_eq!(receipt.effects.len(), 1);
    assert!(receipt.effects[0].is_observed);
    assert_eq!(
        store.source_status(),
        Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted)
    );
    let still_current = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::super::super::request(node.clone(), source.clone(), query_policy, &artifact, None),
    )
    .map_err(|_| "independent current observation")?;
    assert!(matches!(
        still_current,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Page { .. }
    ));
    observe_current(
        &mut host,
        &source,
        &record.artifact_id,
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn,
    )?;
    let before = host.source_reads;
    let blocked = neural_stream_memory_ir_shell::summary_zoom::zoom::execute(
        &mut host,
        super::super::super::request(node, source, query_policy, &artifact, Some(cursor)),
    )
    .map_err(|_| "withdrawn historical read audit")?;
    assert_eq!(
        blocked,
        neural_stream_memory_ir_shell::summary_zoom::zoom::Response::Unavailable
    );
    assert_eq!(host.source_reads, before);
    Ok(())
}
