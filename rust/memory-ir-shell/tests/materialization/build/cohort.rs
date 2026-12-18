#[test]
fn authenticated_execution_must_preserve_every_native_build_reference()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for index in 0..9 {
        let mut host = case.host(&bytes)?;
        let mut facts = host.response.map_err(|error| format!("{error:?}"))?;
        let mut draft = case.plan.request().bindings().clone();
        super::training_fixtures::change_build(&mut draft, index, super::training_fixtures::id(90));
        facts
            .context
            .witness
            .as_mut()
            .ok_or("missing fixture witness")?
            .build = draft.build;
        host.response = Ok(facts);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(
                super::native_fixture::DomainError::WitnessMismatch
            ))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}

#[test]
fn authenticated_execution_must_preserve_limits_and_output_schemas()
-> super::native_fixture::TestResult {
    let case = super::native_fixture::case()?;
    let bytes = case.records()?;
    for index in 0..8 {
        let mut host = case.host(&bytes)?;
        let mut facts = host.response.map_err(|error| format!("{error:?}"))?;
        let witness = facts
            .context
            .witness
            .as_mut()
            .ok_or("missing fixture witness")?;
        match index {
            0..=5 => super::training_fixtures::change_limit(&mut witness.limits, index, 1),
            6 => witness.outputs.tensor_format = super::training_fixtures::id(90),
            _ => witness.outputs.transcript_schema = super::training_fixtures::id(90),
        }
        host.response = Ok(facts);
        assert_eq!(
            case.inspect(&bytes, &mut host),
            Err(super::native_fixture::Error::Domain(
                super::native_fixture::DomainError::WitnessMismatch
            ))
        );
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}
