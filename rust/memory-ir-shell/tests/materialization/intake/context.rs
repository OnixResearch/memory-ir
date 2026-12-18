#[test]
fn a_forged_complete_plan_cannot_reuse_prior_record_authentication()
-> super::native_fixture::TestResult {
    let mut case = super::read_fixture::case()?;
    let mut draft = case.native.plan.request().bindings().clone();
    draft.inputs.base_model = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
        super::native_fixture::digest(b"changed model"),
    );
    let request = super::training_fixtures::admit(draft)?;
    let binding = case.native.plan.binding();
    let facts = super::training_fixtures::facts(&request, binding);
    case.native.plan =
        neural_stream_memory_ir_core::materialization::training::plan(request, binding, facts)
            .map_err(|error| format!("{error:?}"))?;
    let attempt = case.load();
    assert_eq!(
        attempt.failure,
        Some(neural_stream_memory_ir_shell::materialization::build::LoadError::Binding)
    );
    assert!(attempt.accepted.is_none());
    assert!(attempt.returned.is_none());
    assert!(case.trace.borrow().is_empty());
    Ok(())
}

// Pins recomputed-plan binding separately from the checked-record binding.
#[test]
fn load_rejects_a_forged_plan_with_the_original_checked_record() -> super::native_fixture::TestResult
{
    let mut case = super::read_fixture::case()?;
    let request = case.native.plan.request().clone();
    let forged = super::training_fixtures::id(93);
    let facts = super::training_fixtures::facts(&request, forged);
    case.native.plan =
        neural_stream_memory_ir_core::materialization::training::plan(request, forged, facts)
            .map_err(|error| format!("{error:?}"))?;
    assert_ne!(case.native.plan.binding(), case.checked.binding().training);
    let attempt = case.load();
    assert_eq!(
        attempt.failure,
        Some(neural_stream_memory_ir_shell::materialization::build::LoadError::Binding)
    );
    assert!(case.trace.borrow().is_empty());
    Ok(())
}

// Pins checked-record binding separately from the canonical current plan.
#[test]
fn load_rejects_a_checked_record_for_another_canonical_plan() -> super::native_fixture::TestResult {
    let mut case = super::read_fixture::case()?;
    let mut draft = case.native.plan.request().bindings().clone();
    draft.inputs.recipe.optimizer = super::training_fixtures::id(94);
    let request = super::training_fixtures::admit(draft)?;
    let projection = neural_stream_memory_ir_shell::materialization::training::project(&request)
        .map_err(|error| format!("{error:?}"))?;
    let facts = super::training_fixtures::facts(&request, projection.binding);
    case.native.plan = neural_stream_memory_ir_core::materialization::training::plan(
        request,
        projection.binding,
        facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(case.native.plan.binding(), projection.binding);
    assert_ne!(case.native.plan.binding(), case.checked.binding().training);
    let attempt = case.load();
    assert_eq!(
        attempt.failure,
        Some(neural_stream_memory_ir_shell::materialization::build::LoadError::Binding)
    );
    assert!(case.trace.borrow().is_empty());
    Ok(())
}

#[test]
fn failed_native_reports_never_open_product_files() -> super::native_fixture::TestResult {
    for outcome in [
        mantle_build_contract::BuildOutcome::Failed,
        mantle_build_contract::BuildOutcome::Cancelled,
        mantle_build_contract::BuildOutcome::TimedOut,
        mantle_build_contract::BuildOutcome::Unknown,
    ] {
        let mut case = super::read_fixture::case()?;
        case.native.observation.outcome = outcome;
        case.native.observation.products.clear();
        if outcome == mantle_build_contract::BuildOutcome::Unknown {
            case.native.observation.receipt_identity = None;
        }
        rebind(&mut case)?;
        let attempt = case.load();
        assert_eq!(
            attempt.failure,
            Some(
                neural_stream_memory_ir_shell::materialization::build::LoadError::Domain(
                    neural_stream_memory_ir_core::materialization::build::Error::NotSuccessful,
                )
            )
        );
        assert!(attempt.accepted.is_none());
        assert!(attempt.returned.is_none());
        assert_eq!(*case.trace.borrow(), ["evidence"]);
    }
    Ok(())
}

#[test]
fn accepted_bytes_retain_cache_provenance_without_claiming_fresh_training()
-> super::native_fixture::TestResult {
    for kind in [
        mantle_build_contract::CacheKind::Local,
        mantle_build_contract::CacheKind::Substitution,
    ] {
        let mut case = super::read_fixture::case()?;
        case.native.observation.cache = mantle_build_contract::CacheObservation {
            kind,
            source_identity: Some(case.native.request.effect_identity.clone()),
        };
        rebind(&mut case)?;
        let expected = case.checked.inspection().observation().cache;
        let attempt = case.load();
        assert_eq!(attempt.failure, None);
        assert_eq!(
            attempt
                .accepted
                .ok_or("accepted")?
                .evidence()
                .inspection()
                .observation()
                .cache,
            expected
        );
    }
    Ok(())
}

fn rebind(case: &mut super::read_fixture::Case) -> super::native_fixture::TestResult {
    case.native.observation.identity =
        mantle_build_contract::observation_identity(&case.native.observation);
    let records = case.native.records()?;
    let mut host = case.native.host(&records)?;
    case.checked = case
        .native
        .inspect(&records, &mut host)
        .map_err(|error| format!("{error:?}"))?;
    let mut before = host.response.map_err(|error| format!("{error:?}"))?;
    before.context.authority.now = 103;
    let mut after = before;
    after.context.authority.now = 105;
    case.facts(before, after);
    Ok(())
}
