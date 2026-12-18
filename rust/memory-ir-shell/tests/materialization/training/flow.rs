#[derive(Default)]
struct Readiness {
    calls: usize,
    missing_trainer: bool,
    stale: bool,
    denied: bool,
    failure: Option<neural_stream_memory_ir_shell::materialization::PortFailure>,
}

impl neural_stream_memory_ir_shell::materialization::training::ReadinessPort for Readiness {
    fn current_readiness(
        &mut self,
        request: &super::training_fixtures::Request,
        binding: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        super::training_fixtures::Facts,
        neural_stream_memory_ir_shell::materialization::PortFailure,
    > {
        self.calls = self.calls.saturating_add(1);
        self.failure.map_or(Ok(()), Err)?;
        let mut facts = super::training_fixtures::facts(request, binding);
        if self.missing_trainer {
            facts.trainer = None;
        }
        facts.inputs_current = !self.stale;
        facts.allowed = !self.denied;
        Ok(facts)
    }
}

#[test]
fn preparation_binds_the_exact_request_and_remains_planned() -> super::training_fixtures::TestResult
{
    let draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    let mut port = Readiness::default();
    let prepared =
        neural_stream_memory_ir_shell::materialization::training::prepare(&mut port, draft, policy)
            .map_err(|error| format!("{error:?}"))?;
    assert_eq!(port.calls, 1);
    assert_eq!(prepared.projection.binding, prepared.plan.binding());
    assert_eq!(
        prepared.plan.status(),
        neural_stream_memory_ir_core::materialization::AdapterStatus::Planned
    );
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::verify(
            prepared.plan.request(),
            &prepared.projection.packed
        ),
        Ok(())
    );
    Ok(())
}

#[test]
fn malformed_requests_fail_before_the_readiness_port() -> super::training_fixtures::TestResult {
    let mut draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    draft.limits.tensor_bytes = 0;
    let mut port = Readiness::default();
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::prepare(&mut port, draft, policy),
        Err(
            neural_stream_memory_ir_shell::materialization::training::Error::Domain(
                neural_stream_memory_ir_core::materialization::training::Error::ResourceLimit
            )
        )
    );
    assert_eq!(port.calls, 0);
    Ok(())
}

#[test]
fn missing_service_stale_inputs_and_denial_produce_no_plan() -> super::training_fixtures::TestResult
{
    let draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    let cases = [
        Readiness {
            missing_trainer: true,
            ..Default::default()
        },
        Readiness {
            stale: true,
            ..Default::default()
        },
        Readiness {
            denied: true,
            ..Default::default()
        },
    ];
    let errors = [
        neural_stream_memory_ir_core::materialization::training::Error::MissingCapability(
            neural_stream_memory_ir_core::materialization::training::Service::Trainer,
        ),
        neural_stream_memory_ir_core::materialization::training::Error::StaleInputs,
        neural_stream_memory_ir_core::materialization::training::Error::AuthorityDenied,
    ];
    for (mut port, error) in cases.into_iter().zip(errors) {
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::prepare(
                &mut port,
                draft.clone(),
                policy
            ),
            Err(neural_stream_memory_ir_shell::materialization::training::Error::Domain(error))
        );
        assert_eq!(port.calls, 1);
    }
    Ok(())
}

#[test]
fn readiness_failures_remain_infrastructure_failures() -> super::training_fixtures::TestResult {
    let draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    for failure in [
        neural_stream_memory_ir_shell::materialization::PortFailure::Unavailable,
        neural_stream_memory_ir_shell::materialization::PortFailure::Timeout,
        neural_stream_memory_ir_shell::materialization::PortFailure::Cancelled,
    ] {
        let mut port = Readiness {
            failure: Some(failure),
            ..Default::default()
        };
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::prepare(
                &mut port,
                draft.clone(),
                policy
            ),
            Err(
                neural_stream_memory_ir_shell::materialization::training::Error::Readiness(failure)
            )
        );
        assert_eq!(port.calls, 1);
    }
    Ok(())
}
