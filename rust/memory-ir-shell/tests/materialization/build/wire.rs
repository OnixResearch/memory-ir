#[test]
fn exact_records_retain_owner_details_and_query_evidence_once() -> super::native_fixture::TestResult
{
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    let expected = host.response.map_err(|error| format!("{error:?}"))?.binding;
    let checked = case
        .inspect(&bytes, &mut host)
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(host.calls, [expected]);
    assert_eq!(checked.native_request(), &case.request);
    assert_eq!(checked.native_observation(), &case.observation);
    assert_eq!(checked.binding(), expected);
    assert_eq!(checked.inspection().scope(), case.scope);
    assert_eq!(checked.inspection().observation().products.len(), 2);
    Ok(())
}

#[test]
fn empty_and_excessive_records_fail_before_evidence_lookup() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let original = case.records()?;
    for (request, limit) in [
        (
            true,
            neural_stream_memory_ir_shell::materialization::build::REQUEST_LIMIT_BYTES,
        ),
        (
            false,
            neural_stream_memory_ir_shell::materialization::build::OBSERVATION_LIMIT_BYTES,
        ),
    ] {
        for length in [0, limit.checked_add(1).ok_or("byte bound overflow")?] {
            let mut bytes = case.records()?;
            if request {
                bytes.request = vec![b' '; length];
            } else {
                bytes.observation = vec![b' '; length];
            }
            let mut host = case.host(&original)?;
            assert_eq!(
                case.inspect(&bytes, &mut host),
                Err(super::native_fixture::Error::RecordLimit)
            );
            assert!(host.calls.is_empty());
        }
    }
    Ok(())
}

#[test]
fn exact_byte_limits_still_decode_complete_records() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let mut bytes = case.records()?;
    bytes.request.resize(
        neural_stream_memory_ir_shell::materialization::build::REQUEST_LIMIT_BYTES,
        b' ',
    );
    bytes.observation.resize(
        neural_stream_memory_ir_shell::materialization::build::OBSERVATION_LIMIT_BYTES,
        b' ',
    );
    let mut host = case.host(&bytes)?;
    assert!(case.inspect(&bytes, &mut host).is_ok());
    assert_eq!(host.calls.len(), 1);
    Ok(())
}

#[test]
fn malformed_duplicate_unknown_and_trailing_data_never_reach_evidence()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    for request in [true, false] {
        for suffix in [
            ",\"schema\":\"duplicate\"}",
            ",\"extra\":true}",
            "}{}",
            "}x",
            "",
        ] {
            let mut bytes = case.records()?;
            let mut host = case.host(&bytes)?;
            let value = if request {
                &mut bytes.request
            } else {
                &mut bytes.observation
            };
            assert_eq!(value.pop(), Some(b'}'));
            value.extend_from_slice(suffix.as_bytes());
            assert_eq!(
                case.inspect(&bytes, &mut host),
                Err(super::native_fixture::Error::Wire)
            );
            assert!(host.calls.is_empty());
        }
    }
    let mut bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    bytes.observation = br#"{"exit_code":0}"#.to_vec();
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::Wire)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn owner_identity_errors_fail_before_authentication() -> super::native_fixture::TestResult {
    let mut case = super::native_fixture::case()?;
    let original = case.records()?;
    let mut host = case.host(&original)?;
    case.observation.identity = case.request.identity.clone();
    assert_eq!(
        case.inspect(&case.records()?, &mut host),
        Err(super::native_fixture::Error::Owner(
            mantle_build_contract::ContractError::ObservationIdentityMismatch
        ))
    );
    assert!(host.calls.is_empty());
    let mut case = super::native_fixture::case()?;
    case.request.candidate_identity = case.request.effect_identity.clone();
    assert_eq!(
        case.inspect(&case.records()?, &mut host),
        Err(super::native_fixture::Error::Owner(
            mantle_build_contract::ContractError::RequestIdentityMismatch
        ))
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn nullable_fields_do_not_allow_duplicate_key_smuggling() -> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    for (old, new) in [
        (
            "\"source_identity\":null",
            "\"source_identity\":null,\"source_identity\":null",
        ),
        (
            "\"receipt_identity\":",
            "\"receipt_identity\":null,\"receipt_identity\":",
        ),
    ] {
        let mut bytes = case.records()?;
        let mut host = case.host(&bytes)?;
        let text = String::from_utf8(bytes.observation).map_err(|error| error.to_string())?;
        assert!(text.contains(old));
        bytes.observation = text.replacen(old, new, 1).into_bytes();
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Wire)
        );
        assert!(host.calls.is_empty());
    }
    Ok(())
}

#[test]
fn different_expected_builder_is_passed_to_the_owner_validator() -> super::native_fixture::TestResult
{
    let mut case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    case.scope.builder = super::training_fixtures::id(90);
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::Owner(
            mantle_build_contract::ContractError::BuilderMismatch
        ))
    );
    assert!(host.calls.is_empty());
    Ok(())
}

#[test]
fn unsupported_product_labels_are_not_silently_assigned_roles() -> super::native_fixture::TestResult
{
    let mut case = super::native_fixture::case()?;
    case.request.required_products[0] = mantle_build_contract::Label::new("binary".to_owned())
        .map_err(|error| error.to_string())?;
    case.request.identity = mantle_build_contract::request_identity(&case.request);
    case.observation.products[0].name = case.request.required_products[0].clone();
    case.observation.request_identity = case.request.identity.clone();
    case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::ProductLabel)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

// Pins required-product label admission when a failed build reports no products.
#[test]
fn unsupported_required_label_is_rejected_without_an_observed_product()
-> super::native_fixture::TestResult {
    let mut case = super::native_fixture::case()?;
    case.request.required_products[0] = mantle_build_contract::Label::new("binary".to_owned())
        .map_err(|error| error.to_string())?;
    case.request.identity = mantle_build_contract::request_identity(&case.request);
    case.scope.invocation = super::native_fixture::identity(&case.request.identity)?;
    case.observation.request_identity = case.request.identity.clone();
    case.observation.outcome = mantle_build_contract::BuildOutcome::Failed;
    case.observation.products.clear();
    case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::ProductLabel)
    );
    assert!(host.calls.is_empty());
    Ok(())
}

// The all-zero digest is the absent identity. A native record naming it is
// refused before evidence lookup, even in a field the scope never projects; a
// different present identity in the same field is still decoded.
#[test]
fn absent_native_identities_are_refused_before_evidence_lookup() -> super::native_fixture::TestResult
{
    let identity = |digit: char| {
        mantle_build_contract::Identity::new(format!(
            "{}{}",
            mantle_build_contract::BLAKE3_PREFIX,
            digit.to_string().repeat(64)
        ))
        .map_err(|error| error.to_string())
    };
    for field in 0..9 {
        for (value, is_absent) in [(identity('0')?, true), (identity('9')?, false)] {
            let mut case = super::native_fixture::case()?;
            match field {
                0 => case.request.idempotency_key = value,
                1 => case.request.effect_identity = value,
                2 => case.request.attempt_identity = value,
                3 => case.request.candidate_identity = value,
                4 => case.request.pipeline_revision_identity = value,
                5 => case.request.plan_identity = value,
                6 => case.request.policy_identity = value,
                7 => case.observation.logs = vec![value],
                _ => case.observation.receipt_identity = Some(value),
            }
            case.request.identity = mantle_build_contract::request_identity(&case.request);
            case.scope.invocation = super::native_fixture::identity(&case.request.identity)?;
            case.observation.request_identity = case.request.identity.clone();
            case.observation.identity =
                mantle_build_contract::observation_identity(&case.observation);
            let bytes = case.records()?;
            let mut host = case.host(&bytes)?;
            let result = case.inspect(&bytes, &mut host);
            if is_absent {
                assert_eq!(result, Err(super::native_fixture::Error::Wire), "{field}");
                assert!(host.calls.is_empty(), "{field}");
            } else {
                assert!(result.is_ok(), "{field}: {result:?}");
                assert_eq!(host.calls.len(), 1, "{field}");
            }
        }
    }
    Ok(())
}
