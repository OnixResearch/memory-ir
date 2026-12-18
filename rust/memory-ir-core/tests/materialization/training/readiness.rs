type Error = neural_stream_memory_ir_core::materialization::training::Error;
type Service = neural_stream_memory_ir_core::materialization::training::Service;

#[test]
fn missing_and_wrong_services_are_not_substituted() -> super::training_fixtures::TestResult {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let binding = super::training_fixtures::id(60);
    let valid = super::training_fixtures::facts(&request, binding);
    let mut missing_trainer = valid;
    missing_trainer.trainer = None;
    let mut missing_materializer = valid;
    missing_materializer.materializer = None;
    let mut wrong_trainer = valid;
    wrong_trainer.trainer = Some(super::training_fixtures::id(99));
    let mut wrong_materializer = valid;
    wrong_materializer.materializer = Some(super::training_fixtures::id(99));
    let cases = [
        (missing_trainer, Error::MissingCapability(Service::Trainer)),
        (
            missing_materializer,
            Error::MissingCapability(Service::Materializer),
        ),
        (wrong_trainer, Error::ServiceMismatch(Service::Trainer)),
        (
            wrong_materializer,
            Error::ServiceMismatch(Service::Materializer),
        ),
    ];
    for (facts, error) in cases {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::plan(
                request.clone(),
                binding,
                facts
            ),
            Err(error)
        );
    }
    assert_eq!(
        request.bindings().services.trainer,
        valid.trainer.ok_or("missing positive trainer")?
    );
    Ok(())
}

#[test]
fn stale_inputs_scope_drift_and_expired_authority_never_produce_a_plan(
) -> super::training_fixtures::TestResult {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let binding = super::training_fixtures::id(60);
    let valid = super::training_fixtures::facts(&request, binding);
    let mut cases = [valid; 7];
    cases[0].inputs_current = false;
    cases[1].request_binding = super::training_fixtures::id(99);
    cases[2].allowed = false;
    cases[3].authority_decision = super::training_fixtures::id(0);
    cases[4].authority_scope = super::training_fixtures::id(99);
    cases[5].observed_at = 101;
    cases[6].current_time = 101;
    let errors = [
        Error::StaleInputs,
        Error::StaleInputs,
        Error::AuthorityDenied,
        Error::AuthorityDenied,
        Error::AuthorityDenied,
        Error::AuthorityTime,
        Error::AuthorityTime,
    ];
    for (facts, error) in cases.into_iter().zip(errors) {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::plan(
                request.clone(),
                binding,
                facts
            ),
            Err(error)
        );
    }
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::plan(
            request,
            super::training_fixtures::id(0),
            valid
        ),
        Err(Error::StaleInputs)
    );
    Ok(())
}

#[test]
fn absent_request_binding_cannot_produce_a_training_plan() -> super::training_fixtures::TestResult {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let absent = super::training_fixtures::id(0);
    let mut facts = super::training_fixtures::facts(&request, absent);
    facts.request_binding = absent;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::plan(request, absent, facts),
        Err(Error::StaleInputs)
    );
    Ok(())
}
