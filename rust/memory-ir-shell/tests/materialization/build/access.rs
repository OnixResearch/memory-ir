#[test]
fn unavailable_denied_timed_out_and_cancelled_authentication_never_retry()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for failure in [
        super::native_fixture::PortFailure::MissingCapability,
        super::native_fixture::PortFailure::Unavailable,
        super::native_fixture::PortFailure::AuthorityRevoked,
        super::native_fixture::PortFailure::Timeout,
        super::native_fixture::PortFailure::Cancelled,
    ] {
        let mut host = case.host(&bytes)?;
        host.response = Err(failure);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Evidence(failure))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn missing_execution_evidence_and_read_denial_remain_distinct() -> super::native_fixture::TestResult
{
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for missing in [true, false] {
        let mut host = case.host(&bytes)?;
        let mut facts = host.response.map_err(|error| format!("{error:?}"))?;
        let expected = if missing {
            facts.context.witness = None;
            super::native_fixture::DomainError::WitnessMismatch
        } else {
            facts.context.authority.allowed = false;
            super::native_fixture::DomainError::AuthorityDenied
        };
        host.response = Ok(facts);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(expected))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn stale_authority_and_unverified_inputs_cannot_authenticate_a_plan()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for index in 0..3 {
        let mut host = case.host(&bytes)?;
        let mut facts = host.response.map_err(|error| format!("{error:?}"))?;
        let expected = match index {
            0 => {
                facts.context.authority.now = facts.context.authority.valid_until;
                super::native_fixture::DomainError::AuthorityTime
            }
            1 => {
                facts.context.authority.observed_at = facts
                    .context
                    .authority
                    .now
                    .checked_add(1)
                    .ok_or("time overflow")?;
                super::native_fixture::DomainError::AuthorityTime
            }
            _ => {
                facts
                    .context
                    .witness
                    .as_mut()
                    .ok_or("missing fixture witness")?
                    .inputs_verified = false;
                super::native_fixture::DomainError::WitnessMismatch
            }
        };
        host.response = Ok(facts);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(expected))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn changed_executable_is_not_hidden_by_a_matching_builder() -> super::native_fixture::TestResult {
    let mut case = super::native_fixture::case()?;
    let bytes = case.records()?;
    let mut host = case.host(&bytes)?;
    case.scope.executable = super::training_fixtures::id(90);
    assert_eq!(
        case.inspect(&bytes, &mut host),
        Err(super::native_fixture::Error::Domain(
            super::native_fixture::DomainError::WitnessMismatch
        ))
    );
    assert_eq!(host.calls.len(), 1);
    Ok(())
}
