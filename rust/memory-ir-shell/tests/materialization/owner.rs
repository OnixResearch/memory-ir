//! Published owner fixtures in the actual shell dependency graph, not a trainer.

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fixture {
    schema: String,
    pub(super) request: mantle_build_contract::BuildRequest,
    pub(super) success: mantle_build_contract::BuildObservation,
    cache_success: mantle_build_contract::BuildObservation,
    failure: mantle_build_contract::BuildObservation,
}

pub(super) fn fixture() -> Result<Fixture, serde_json::Error> {
    let value: Fixture = serde_json::from_str(include_str!("mantle-producer.json"))?;
    assert_eq!(value.schema, "mantle.build-producer-fixtures.v1");
    assert_eq!(value.request.schema, mantle_build_contract::REQUEST_SCHEMA);
    Ok(value)
}

// r[verify parametric_memory.reuse]
#[test]
fn published_request_success_cache_and_failure_identities_link_unchanged()
-> Result<(), serde_json::Error> {
    let value = fixture()?;
    assert_eq!(
        mantle_build_contract::request_identity(&value.request),
        value.request.identity
    );
    assert_eq!(
        mantle_build_contract::validate_request(&value.request),
        Ok(())
    );
    for observed in [&value.success, &value.cache_success, &value.failure] {
        assert_eq!(
            mantle_build_contract::observation_identity(observed),
            observed.identity
        );
        assert_eq!(
            mantle_build_contract::validate_observation(
                &value.request,
                &value.success.builder_identity,
                observed
            ),
            Ok(())
        );
    }
    Ok(())
}

#[test]
fn changed_request_and_recomputed_missing_products_remain_rejected() -> Result<(), serde_json::Error>
{
    let mut value = fixture()?;
    value.request.candidate_identity = value.request.effect_identity.clone();
    assert_eq!(
        mantle_build_contract::validate_request(&value.request),
        Err(mantle_build_contract::ContractError::RequestIdentityMismatch)
    );
    let mut value = fixture()?;
    assert!(value.cache_success.products.pop().is_some());
    value.cache_success.identity =
        mantle_build_contract::observation_identity(&value.cache_success);
    assert_eq!(
        mantle_build_contract::validate_observation(
            &value.request,
            &value.success.builder_identity,
            &value.cache_success
        ),
        Err(mantle_build_contract::ContractError::ProductMismatch)
    );
    Ok(())
}

#[test]
fn generic_exit_and_recomputed_unknown_receipt_cannot_become_success()
-> Result<(), serde_json::Error> {
    assert!(
        serde_json::from_str::<mantle_build_contract::BuildObservation>(r#"{"exit_code":0}"#)
            .is_err()
    );
    let mut value = fixture()?;
    value.success.outcome = mantle_build_contract::BuildOutcome::Unknown;
    value.success.identity = mantle_build_contract::observation_identity(&value.success);
    assert_eq!(
        mantle_build_contract::validate_observation(
            &value.request,
            &value.success.builder_identity,
            &value.success
        ),
        Err(mantle_build_contract::ContractError::OutcomeContradiction)
    );
    Ok(())
}

#[test]
fn upstream_admission_still_does_not_supply_consumer_worker_or_store_authority()
-> Result<(), serde_json::Error> {
    let mut value = fixture()?;
    let original = value.success.clone();
    value.success.worker_identity = value.success.builder_identity.clone();
    value.success.store_identity = value.success.request_identity.clone();
    value.success.identity = mantle_build_contract::observation_identity(&value.success);
    assert_ne!(value.success.worker_identity, original.worker_identity);
    assert_ne!(value.success.store_identity, original.store_identity);
    assert_eq!(
        mantle_build_contract::validate_observation(
            &value.request,
            &value.success.builder_identity,
            &value.success
        ),
        Ok(())
    );
    // The consumer core must still compare its separately authenticated scope.
    Ok(())
}
