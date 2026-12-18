type Error = neural_stream_memory_ir_core::materialization::training::Error;

#[test]
fn a_complete_request_needs_no_future_tensor_or_verification_result(
) -> super::training_fixtures::TestResult {
    let draft = super::training_fixtures::draft()?;
    let request = super::training_fixtures::admit(draft.clone())?;
    assert_eq!(request.bindings().output, draft.output);
    assert_eq!(request.bindings().inputs.recipe, draft.inputs.recipe);
    let binding = super::training_fixtures::id(60);
    let facts = super::training_fixtures::facts(&request, binding);
    let plan = neural_stream_memory_ir_core::materialization::training::plan(
        request.clone(),
        binding,
        facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(plan.request(), &request);
    assert_eq!(
        plan.status(),
        neural_stream_memory_ir_core::materialization::AdapterStatus::Planned
    );
    assert_eq!(plan.binding(), binding);
    assert_eq!(plan.readiness(), facts);
    Ok(())
}

#[test]
fn every_required_metadata_and_native_build_identity_rejects_zero(
) -> super::training_fixtures::TestResult {
    for index in 0..19 {
        let mut draft = super::training_fixtures::draft()?;
        super::training_metadata::change(&mut draft, index, super::training_fixtures::id(0));
        let policy = super::training_fixtures::policy(&draft);
        assert!(matches!(
            neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
            Err(Error::Input(
                neural_stream_memory_ir_core::materialization::Error::MissingIdentity(_)
            ))
        ));
    }
    for index in 0..9 {
        let mut draft = super::training_fixtures::draft()?;
        super::training_fixtures::change_build(&mut draft, index, super::training_fixtures::id(0));
        let policy = super::training_fixtures::policy(&draft);
        assert!(matches!(
            neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
            Err(Error::Input(_))
        ));
    }
    Ok(())
}

#[test]
fn all_resource_limits_are_positive_and_do_not_exceed_current_policy(
) -> super::training_fixtures::TestResult {
    let original = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&original);
    for index in 0..6 {
        for value in [0, u64::MAX] {
            let mut draft = original.clone();
            super::training_fixtures::change_limit(&mut draft.limits, index, value);
            assert_eq!(
                neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
                Err(Error::ResourceLimit)
            );
        }
        let mut invalid_policy = policy;
        super::training_fixtures::change_limit(&mut invalid_policy.limits, index, 0);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::training::admit(
                original.clone(),
                invalid_policy
            ),
            Err(Error::ResourceLimit)
        );
    }
    assert!(
        neural_stream_memory_ir_core::materialization::training::admit(original, policy).is_ok()
    );
    Ok(())
}

#[test]
fn policy_network_and_coordinator_epoch_changes_fail_closed() -> super::training_fixtures::TestResult
{
    let mut draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    let mut wrong_policy = policy;
    wrong_policy.identity = super::training_fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(draft.clone(), wrong_policy),
        Err(Error::PolicyMismatch)
    );
    draft.build.network_allowed = true;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(draft.clone(), policy),
        Err(Error::NetworkDenied)
    );
    draft.build.network_allowed = false;
    draft.inputs.repository_epoch = super::training_fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
        Err(Error::CoordinatorEpoch)
    );
    Ok(())
}

// A coordinator cannot admit a training request without its action protocol identity.
#[test]
fn zero_coordinator_action_protocol_is_refused() -> super::training_fixtures::TestResult {
    let mut draft = super::training_fixtures::draft()?;
    draft
        .inputs
        .coordinator
        .as_mut()
        .expect("fixture has a coordinator")
        .action_protocol = super::training_fixtures::id(0);
    let policy = super::training_fixtures::policy(&draft);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
        Err(Error::Input(
            neural_stream_memory_ir_core::materialization::Error::MissingIdentity(
                "action_protocol"
            )
        ))
    );
    Ok(())
}

// A coordinator repository epoch is required independently of the input epoch match.
#[test]
fn zero_coordinator_repository_epoch_is_refused() -> super::training_fixtures::TestResult {
    let mut draft = super::training_fixtures::draft()?;
    draft
        .inputs
        .coordinator
        .as_mut()
        .expect("fixture has a coordinator")
        .repository_epoch = super::training_fixtures::id(0);
    let policy = super::training_fixtures::policy(&draft);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(draft, policy),
        Err(Error::Input(
            neural_stream_memory_ir_core::materialization::Error::MissingIdentity(
                "coordinator_epoch"
            )
        ))
    );
    Ok(())
}

#[test]
fn sources_preserve_distinct_artifacts_and_canonical_order() -> super::training_fixtures::TestResult
{
    let draft = super::training_fixtures::draft()?;
    let policy = super::training_fixtures::policy(&draft);
    let mut reordered = draft.clone();
    reordered.inputs.sources.reverse();
    assert_eq!(
        super::training_fixtures::admit(draft.clone())?,
        super::training_fixtures::admit(reordered)?
    );
    let mut duplicate = draft.clone();
    duplicate
        .inputs
        .sources
        .push(duplicate.inputs.sources[0].clone());
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(duplicate, policy),
        Err(Error::Input(
            neural_stream_memory_ir_core::materialization::Error::DuplicateSource
        ))
    );
    let mut empty = draft;
    empty.inputs.sources.clear();
    assert_eq!(
        neural_stream_memory_ir_core::materialization::training::admit(empty, policy),
        Err(Error::Input(
            neural_stream_memory_ir_core::materialization::Error::InvalidSourceCount
        ))
    );
    Ok(())
}
