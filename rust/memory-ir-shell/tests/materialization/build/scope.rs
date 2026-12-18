#[test]
fn equivalent_json_cannot_borrow_authentication_for_different_bytes()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    for request in [true, false] {
        let mut bytes = case.records()?;
        let mut host = case.host(&bytes)?;
        let value = if request {
            &mut bytes.request
        } else {
            &mut bytes.observation
        };
        value.push(b' ');
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(
                super::native_fixture::DomainError::RecordMismatch
            ))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn complete_plan_binding_is_recomputed_before_evidence_lookup() -> super::native_fixture::TestResult
{
    let mut case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    let request = case.plan.request().clone();
    let forged = super::training_fixtures::id(90);
    let facts = super::training_fixtures::facts(&request, forged);
    case.plan =
        neural_stream_memory_ir_core::materialization::training::plan(request, forged, facts)
            .map_err(|error| format!("{error:?}"))?;
    case.scope.training = forged;
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::TrainingBinding)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

// Pins the plan-binding check independently of the caller's scope binding.
#[test]
fn canonical_plan_binding_is_checked_before_a_matching_scope() -> super::native_fixture::TestResult
{
    let mut case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    let request = case.plan.request().clone();
    let forged = super::training_fixtures::id(91);
    let facts = super::training_fixtures::facts(&request, forged);
    case.plan =
        neural_stream_memory_ir_core::materialization::training::plan(request, forged, facts)
            .map_err(|error| format!("{error:?}"))?;
    assert_ne!(case.scope.training, case.plan.binding());
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::TrainingBinding)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

// Pins the scope-binding check independently of the canonical plan binding.
#[test]
fn canonical_plan_rejects_a_different_scope_binding() -> super::native_fixture::TestResult {
    let mut case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    let canonical = case.plan.binding();
    case.scope.training = super::training_fixtures::id(92);
    assert_ne!(case.scope.training, canonical);
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::TrainingBinding)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn native_request_fields_cannot_rebind_an_existing_execution() -> super::native_fixture::TestResult
{
    let mut case = super::native_fixture::case()?;
    let original = case.records()?;
    let mut host = case.host(&original)?;
    case.request.plan_identity = case.request.effect_identity.clone();
    case.request.identity = mantle_build_contract::request_identity(&case.request);
    case.observation.request_identity = case.request.identity.clone();
    case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
    let bytes = case.records()?;
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::Domain(
            super::native_fixture::DomainError::RecordMismatch
        ))
    );
    assert_eq!(host.calls.len(), 1);
    // Even authenticated replacement records cannot borrow the old invocation.
    let mut host = case.host(&bytes)?;
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::Domain(
            super::native_fixture::DomainError::RecordMismatch
        ))
    );
    Ok(())
}

#[test]
fn native_record_binding_cannot_replace_product_identity_meaning()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for kind in [
        neural_stream_memory_ir_core::materialization::build::IdentityKind::NativeArchive,
        neural_stream_memory_ir_core::materialization::build::IdentityKind::Attestation,
        neural_stream_memory_ir_core::materialization::build::IdentityKind::Unknown,
    ] {
        let mut host = case.host(&bytes)?;
        let mut facts = host.response.map_err(|error| format!("{error:?}"))?;
        facts.product_kind = kind;
        host.response = Ok(facts);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(
                super::native_fixture::DomainError::ProductIdentityKind
            ))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn owner_valid_worker_store_and_product_substitutions_are_rejected()
-> super::native_fixture::TestResult {
    for index in 0..3 {
        let mut case = super::native_fixture::case()?;
        match index {
            0 => case.observation.worker_identity = case.request.identity.clone(),
            1 => case.observation.store_identity = case.request.identity.clone(),
            _ => case.observation.products[0].store_identity = case.request.identity.clone(),
        }
        case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
        let bytes = case.records()?;
        let mut host = case.host(&bytes)?;
        let error = if index == 2 {
            super::native_fixture::DomainError::ProductMismatch
        } else {
            super::native_fixture::DomainError::ObservationMismatch
        };
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(error))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}
