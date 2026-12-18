// Cache is closed over None, Local and Substitution; this test exercises all values, so the
// final wildcard refusal in native observation validation is unreachable.
#[test]
fn fresh_and_cached_success_retain_provenance_without_a_trained_status(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let caches = [
        neural_stream_memory_ir_core::materialization::build::Cache::None,
        neural_stream_memory_ir_core::materialization::build::Cache::Local(
            super::build_fixtures::id(80),
        ),
        neural_stream_memory_ir_core::materialization::build::Cache::Substitution(
            super::build_fixtures::id(81),
        ),
    ];
    for cache in caches {
        let mut observed = super::build_fixtures::observation();
        observed.cache = cache;
        let inspection = super::build_fixtures::inspect(
            &request,
            super::build_fixtures::context(&request),
            observed.clone(),
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(inspection.observation(), &observed);
        let evidence = super::build_fixtures::accept(
            &request,
            inspection,
            super::build_fixtures::context(&request),
            super::build_fixtures::contents(),
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(evidence.inspection().observation().cache, cache);
        assert_eq!(
            evidence.products(),
            &super::build_fixtures::contents().products
        );
    }
    Ok(())
}

#[test]
fn wire_validation_cannot_replace_expected_builder_worker_or_store(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    assert!(super::build_fixtures::inspect(
        &request,
        super::build_fixtures::context(&request),
        super::build_fixtures::observation()
    )
    .is_ok());
    for index in 0..5 {
        let mut value = super::build_fixtures::observation();
        let fields = [
            &mut value.invocation,
            &mut value.builder,
            &mut value.worker,
            &mut value.store,
            &mut value.identity,
        ];
        *fields[index] = super::build_fixtures::id(90);
        assert_eq!(
            super::build_fixtures::inspect(
                &request,
                super::build_fixtures::context(&request),
                value
            ),
            Err(super::build_fixtures::Error::ObservationMismatch)
        );
    }
    Ok(())
}

#[test]
fn a_different_authenticated_observation_cannot_replace_this_execution(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let mut context = super::build_fixtures::context(&request);
    context
        .witness
        .as_mut()
        .ok_or("fixture witness missing")?
        .observation = super::build_fixtures::id(90);
    assert_eq!(
        super::build_fixtures::inspect(&request, context, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::ObservationMismatch)
    );
    Ok(())
}

#[test]
fn product_roles_and_stores_are_exact_and_complete() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let original = super::build_fixtures::observation();
    assert_eq!(original.products.len(), 2);
    let mut empty = original.clone();
    empty.products.clear();
    let mut missing = original.clone();
    missing.products.pop();
    let mut swapped = original.clone();
    swapped.products.swap(0, 1);
    let mut rebound = original.clone();
    rebound.products[0].store = super::build_fixtures::id(90);
    let mut zero = original;
    zero.products[1].artifact = super::build_fixtures::id(0);
    for value in [empty, missing, swapped, rebound, zero] {
        assert_eq!(
            super::build_fixtures::inspect(
                &request,
                super::build_fixtures::context(&request),
                value
            ),
            Err(super::build_fixtures::Error::ProductMismatch)
        );
    }
    Ok(())
}

#[test]
fn missing_receipts_and_cache_sources_cannot_admit_success() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for receipt in [None, Some(super::build_fixtures::id(0))] {
        let mut value = super::build_fixtures::observation();
        value.receipt = receipt;
        assert_eq!(
            super::build_fixtures::inspect(
                &request,
                super::build_fixtures::context(&request),
                value
            ),
            Err(super::build_fixtures::Error::ObservationMismatch)
        );
    }
    let mut value = super::build_fixtures::observation();
    value.cache = neural_stream_memory_ir_core::materialization::build::Cache::Local(
        super::build_fixtures::id(0),
    );
    assert_eq!(
        super::build_fixtures::inspect(&request, super::build_fixtures::context(&request), value),
        Err(super::build_fixtures::Error::ObservationMismatch)
    );
    Ok(())
}

#[test]
fn unsuccessful_native_states_never_accept_contents() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let outcomes = [
        neural_stream_memory_ir_core::materialization::build::Outcome::Failed,
        neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled,
        neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut,
        neural_stream_memory_ir_core::materialization::build::Outcome::Unknown,
    ];
    for outcome in outcomes {
        let mut value = super::build_fixtures::observation();
        value.outcome = outcome;
        value.products.clear();
        if outcome == neural_stream_memory_ir_core::materialization::build::Outcome::Unknown {
            value.receipt = None;
        }
        let inspection = super::build_fixtures::inspect(
            &request,
            super::build_fixtures::context(&request),
            value,
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(inspection.observation().outcome, outcome);
        assert_eq!(
            super::build_fixtures::accept(
                &request,
                inspection,
                super::build_fixtures::context(&request),
                super::build_fixtures::contents()
            ),
            Err(super::build_fixtures::Error::NotSuccessful)
        );
    }
    Ok(())
}

// A build that did not succeed may advertise fewer products, but never an absent
// identity: every advertised artifact and store must be present, for every outcome.
#[test]
fn unsuccessful_outcomes_refuse_absent_product_identities() -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for outcome in [
        neural_stream_memory_ir_core::materialization::build::Outcome::Failed,
        neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled,
        neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut,
        neural_stream_memory_ir_core::materialization::build::Outcome::Unknown,
    ] {
        let mut original = super::build_fixtures::observation();
        original.outcome = outcome;
        if outcome == neural_stream_memory_ir_core::materialization::build::Outcome::Unknown {
            original.receipt = None;
        }
        let inspection = super::build_fixtures::inspect(
            &request,
            super::build_fixtures::context(&request),
            original.clone(),
        )
        .map_err(|e| format!("{e:?}"))?;
        assert_eq!(inspection.observation(), &original);
        let mut zero_tensor = original.clone();
        zero_tensor.products[0].artifact = super::build_fixtures::id(0);
        let mut zero_transcript = original.clone();
        zero_transcript.products[1].artifact = super::build_fixtures::id(0);
        let mut zero_store = original.clone();
        zero_store.products[1].store = super::build_fixtures::id(0);
        let mut lone_zero = original;
        lone_zero.products.pop();
        lone_zero.products[0].artifact = super::build_fixtures::id(0);
        for value in [zero_tensor, zero_transcript, zero_store, lone_zero] {
            assert_eq!(
                super::build_fixtures::inspect(
                    &request,
                    super::build_fixtures::context(&request),
                    value
                ),
                Err(super::build_fixtures::Error::ProductMismatch),
                "{outcome:?}"
            );
        }
    }
    Ok(())
}

// Every outcome keeps the product contract: each advertised product takes a
// later role than the one before it and sits in the scope's store. Only a
// success must advertise both roles; fewer products remain a failure record.
#[test]
fn unsuccessful_products_keep_role_order_and_the_scope_store() -> super::build_fixtures::TestResult
{
    let request = super::build_fixtures::request()?;
    for outcome in [
        neural_stream_memory_ir_core::materialization::build::Outcome::Failed,
        neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled,
        neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut,
        neural_stream_memory_ir_core::materialization::build::Outcome::Unknown,
    ] {
        let mut original = super::build_fixtures::observation();
        original.outcome = outcome;
        if outcome == neural_stream_memory_ir_core::materialization::build::Outcome::Unknown {
            original.receipt = None;
        }
        let mut tensor_only = original.clone();
        tensor_only.products.pop();
        let mut transcript_only = original.clone();
        transcript_only.products.remove(0);
        let mut none = original.clone();
        none.products.clear();
        for value in [original.clone(), tensor_only, transcript_only, none] {
            let inspection = super::build_fixtures::inspect(
                &request,
                super::build_fixtures::context(&request),
                value.clone(),
            )
            .map_err(|e| format!("{e:?}"))?;
            assert_eq!(inspection.observation(), &value);
        }
        let mut swapped = original.clone();
        swapped.products.swap(0, 1);
        let mut identical = original.clone();
        identical.products[1] = identical.products[0];
        let mut second_tensor = original.clone();
        second_tensor.products[1].role =
            neural_stream_memory_ir_core::materialization::build::Role::Tensor;
        let mut first_transcript = original.clone();
        first_transcript.products[0].role =
            neural_stream_memory_ir_core::materialization::build::Role::Transcript;
        let mut rebound = original.clone();
        rebound.products[0].store = super::build_fixtures::id(90);
        let mut lone_rebound = original;
        lone_rebound.products.remove(0);
        lone_rebound.products[0].store = super::build_fixtures::id(90);
        for value in [
            swapped,
            identical,
            second_tensor,
            first_transcript,
            rebound,
            lone_rebound,
        ] {
            assert_eq!(
                super::build_fixtures::inspect(
                    &request,
                    super::build_fixtures::context(&request),
                    value
                ),
                Err(super::build_fixtures::Error::ProductMismatch),
                "{outcome:?}"
            );
        }
    }
    Ok(())
}
