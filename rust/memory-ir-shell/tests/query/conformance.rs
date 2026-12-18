mod support;

// r[verify query_extraction.boundary.port]
#[test]
fn authoritative_query_returns_stable_bounded_receipt() -> support::TestResult {
    let mut adapter = support::Adapter::new(support::Mode::Exact);
    let response = neural_stream_memory_ir_shell::query::execute(
        &mut adapter,
        support::request()?,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Authoritative,
    )
    .map_err(|_error| "authoritative query must succeed")?;
    assert_eq!(
        response.receipt.selected_source,
        neural_stream_memory_ir_shell::query::SelectedSource::Authoritative
    );
    assert_eq!(response.page.records.len(), 2);
    assert!(response.page.truncated);
    assert!(!response.receipt.relevance_verified);
    assert_eq!(adapter.base_calls, 1);
    assert_eq!(adapter.accelerated_calls, 0);
    assert_eq!(adapter.receipts.len(), 1);
    Ok(())
}

#[test]
fn exact_index_and_cache_pages_are_admitted_only_after_base_comparison() -> support::TestResult {
    let mut index = support::Adapter::new(support::Mode::Exact);
    let index_response = neural_stream_memory_ir_shell::query::execute(
        &mut index,
        support::request()?,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Index,
    )
    .map_err(|_error| "exact index must succeed")?;
    let mut cache = support::Adapter::new(support::Mode::Exact);
    let cache_response = neural_stream_memory_ir_shell::query::execute(
        &mut cache,
        support::request()?,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Cache,
    )
    .map_err(|_error| "exact cache must succeed")?;
    assert_eq!(
        index_response.receipt.selected_source,
        neural_stream_memory_ir_shell::query::SelectedSource::Index
    );
    assert_eq!(
        cache_response.receipt.selected_source,
        neural_stream_memory_ir_shell::query::SelectedSource::Cache
    );
    assert_eq!(index.base_calls, 1);
    assert_eq!(index.accelerated_calls, 1);
    assert_eq!(cache.base_calls, 1);
    assert_eq!(cache.accelerated_calls, 1);
    Ok(())
}

#[test]
fn missing_partial_stale_duplicate_and_corrupt_accelerators_use_base() -> support::TestResult {
    let modes = [
        support::Mode::Missing,
        support::Mode::Partial,
        support::Mode::Stale,
        support::Mode::Duplicate,
        support::Mode::Corrupt,
    ];
    for mode in modes {
        let mut adapter = support::Adapter::new(mode);
        let response = neural_stream_memory_ir_shell::query::execute(
            &mut adapter,
            support::request()?,
            support::policy(),
            neural_stream_memory_ir_shell::query::Source::Index,
        )
        .map_err(|_error| "fallback query must succeed")?;
        assert_eq!(
            response.receipt.selected_source,
            neural_stream_memory_ir_shell::query::SelectedSource::Authoritative
        );
        assert_eq!(response.page.records.len(), 2);
        assert_eq!(adapter.base_calls, 1);
        assert_eq!(adapter.accelerated_calls, 1);
        assert!(response.receipt.fallback.is_some());
    }
    Ok(())
}

// r[verify query_extraction.behavior.fixture]
#[test]
fn authority_and_stale_continuation_fail_before_repository_access() -> support::TestResult {
    let mut denied = support::request()?;
    denied
        .filters
        .fields
        .push(neural_stream_memory_ir_query_core::query::Field::Content);
    let mut denied_adapter = support::Adapter::new(support::Mode::Exact);
    let denied_result = neural_stream_memory_ir_shell::query::execute(
        &mut denied_adapter,
        denied,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Index,
    );
    let mut stale = support::request()?;
    stale.continuation = Some(neural_stream_memory_ir_query_core::query::Continuation {
        identity: support::identity(70),
        epoch: support::epoch(99),
        policy_identity: support::identity(40),
        filters_identity: support::identity(5),
        ordering_identity: support::identity(41),
        last_content_identity: support::identity(10),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("episode-a")
            .map_err(|_error| "artifact id must validate")?,
    });
    let mut stale_adapter = support::Adapter::new(support::Mode::Exact);
    let stale_result = neural_stream_memory_ir_shell::query::execute(
        &mut stale_adapter,
        stale,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Cache,
    );
    assert!(matches!(
        denied_result,
        Err(
            neural_stream_memory_ir_shell::query::OperationFailure::Domain(
                neural_stream_memory_ir_query_core::query::Error::AuthorityDenied
            )
        )
    ));
    assert!(matches!(
        stale_result,
        Err(
            neural_stream_memory_ir_shell::query::OperationFailure::Domain(
                neural_stream_memory_ir_query_core::query::Error::StaleContinuation
            )
        )
    ));
    assert_eq!(denied_adapter.base_calls, 0);
    assert_eq!(stale_adapter.base_calls, 0);
    Ok(())
}

#[test]
fn recall_uses_the_same_port_and_cannot_expand_model_authority() -> support::TestResult {
    let request = support::request()?;
    let mut accepted_adapter = support::Adapter::new(support::Mode::Exact);
    let accepted = neural_stream_memory_ir_shell::query::recall(
        &mut accepted_adapter,
        request.clone(),
        &support::proposal(
            "task:query",
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        )?,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Cache,
    );
    let mut denied_adapter = support::Adapter::new(support::Mode::Exact);
    let denied = neural_stream_memory_ir_shell::query::recall(
        &mut denied_adapter,
        request,
        &support::proposal(
            "task:other",
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        )?,
        support::policy(),
        neural_stream_memory_ir_shell::query::Source::Cache,
    );
    assert!(accepted.is_ok());
    assert!(matches!(
        denied,
        Err(
            neural_stream_memory_ir_shell::query::OperationFailure::Domain(
                neural_stream_memory_ir_query_core::query::Error::RecallExpansion
            )
        )
    ));
    assert_eq!(accepted_adapter.base_calls, 1);
    assert_eq!(denied_adapter.base_calls, 0);
    Ok(())
}
