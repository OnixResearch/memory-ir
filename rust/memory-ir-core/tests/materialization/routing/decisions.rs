use super::route_fixtures::*;

#[test]
fn fresh_promoted_adapters_only_receive_the_exact_inference_target() -> TestResult {
    let case = case()?;
    let result = outcome(&case);
    let Decision::Adapter(permit) = result else {
        return Err(format!("{result:?}"));
    };
    assert_eq!(permit.scope(), case.request.scope);
    assert_eq!(
        permit.target(),
        Target::Adapter(case.manifest.bindings().tensor)
    );
    assert_eq!(permit.decision(), case.authority.decision);
    assert_eq!((permit.not_before(), permit.valid_until()), (11, 20));
    let mut ordinary = case.clone();
    let mut input = draft()?;
    input.coordinator = None;
    ordinary.manifest = admit(input)?;
    ordinary.request.current = context(&ordinary.manifest);
    assert!(matches!(outcome(&ordinary), Decision::Adapter(_)));
    Ok(())
}

#[test]
fn every_nonpromoted_state_and_bad_observation_omits_weights() -> TestResult {
    let baseline = case()?;
    assert!(matches!(outcome(&baseline), Decision::Adapter(_)));
    for status in [
        neural_stream_memory_ir_core::materialization::AdapterStatus::Planned,
        neural_stream_memory_ir_core::materialization::AdapterStatus::TrainedUnverified,
        neural_stream_memory_ir_core::materialization::AdapterStatus::Verified,
        neural_stream_memory_ir_core::materialization::AdapterStatus::Disabled,
        neural_stream_memory_ir_core::materialization::AdapterStatus::Tainted,
        neural_stream_memory_ir_core::materialization::AdapterStatus::RebuiltUnverified,
    ] {
        let mut changed = baseline.clone();
        changed.evidence.status = status;
        fallback_for(&changed, Reason::NotRoutable)?;
        assert_eq!(changed.manifest, baseline.manifest);
    }
    for index in 0..8 {
        let mut changed = baseline.clone();
        match index {
            0 => changed.evidence.promotion = identity(0),
            1 => changed.evidence.verification = identity(90),
            2 => changed.evidence.verified = false,
            3 => changed.evidence.tensor.delta = identity(90),
            4 => changed.evidence.tensor.format = identity(90),
            5 => changed.evidence.tensor.bytes += 1,
            6 => changed.evidence.fenced = true,
            _ => changed.evidence.disable_verified = false,
        }
        fallback_for(&changed, Reason::NotRoutable)?;
    }
    Ok(())
}

#[test]
fn source_and_coordinator_drift_select_current_explicit_memory() -> TestResult {
    let baseline = case()?;
    assert!(matches!(outcome(&baseline), Decision::Adapter(_)));
    assert_eq!(baseline.request.current.dependencies.len(), 2);
    for index in 0..9 {
        let mut changed = baseline.clone();
        let current = &mut changed.request.current;
        match index {
            0 => {
                current.base_model =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(identity(90))
            }
            1 => {
                current.evidence_set =
                    neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(identity(90))
            }
            2 => {
                current.compiler =
                    neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(identity(
                        90,
                    ))
            }
            3 => current.dependencies.clear(),
            4 => current.dependencies[0].content = identity(90),
            5 => {
                current.dependencies[0].status =
                    neural_stream_memory_ir_core::materialization::DependencyStatus::Retracted
            }
            6 => current.coordinator = None,
            7 => {
                if let Some(coordinator) = current.coordinator.as_mut() {
                    coordinator.action_protocol = identity(90);
                }
            }
            _ => {
                let duplicate = current.dependencies[0].clone();
                current.dependencies.push(duplicate);
            }
        }
        fallback_for(&changed, Reason::Tainted)?;
    }
    let mut changed = baseline.clone();
    let epoch = identity(91);
    if let Some(coordinator) = changed.request.current.coordinator.as_mut() {
        coordinator.repository_epoch = epoch;
    }
    changed.request.scope.snapshot.epoch = epoch;
    changed.authority.scope = changed.request.scope;
    changed.evidence.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    fallback_for(&changed, Reason::Tainted)?;
    Ok(())
}

#[test]
fn exact_memory_cannot_fall_back_to_an_unrelated_base_answer() -> TestResult {
    let mut case = case()?;
    case.request.exact_memory_override = true;
    fallback_for(&case, Reason::ExactMemory)?;
    case.fallback.binding.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    case.authority.fallback = Some(case.fallback.binding);
    assert_eq!(outcome(&case), Decision::Denied(Reason::ExactMemory));
    Ok(())
}

#[test]
fn denial_expiry_replay_and_changed_scope_never_grant_adapter_access() -> TestResult {
    let mut case = case()?;
    case.authority.adapter_allowed = false;
    fallback_for(&case, Reason::AuthorityDenied)?;
    case.authority.fallback = None;
    assert_eq!(outcome(&case), Decision::Denied(Reason::AuthorityDenied));
    case.authority.adapter_allowed = true;
    for (observed_at, current_time, valid_until) in [(12, 11, 20), (10, 20, 20), (10, 30, 20)] {
        case.authority.observed_at = observed_at;
        case.authority.current_time = current_time;
        case.authority.valid_until = valid_until;
        assert_eq!(outcome(&case), Decision::Denied(Reason::AuthorityDenied));
    }
    case.authority.scope.input = identity(90);
    assert_eq!(
        outcome(&case),
        Decision::Denied(Reason::ObservationMismatch)
    );
    Ok(())
}

// A zero authority decision identity is absent and cannot issue a route permit.
#[test]
fn zero_authority_decision_is_denied() -> TestResult {
    let mut case = case()?;
    case.authority.decision = identity(0);
    assert_eq!(outcome(&case), Decision::Denied(Reason::AuthorityDenied));
    Ok(())
}

#[test]
fn fallback_requires_its_own_current_admission_and_authority() -> TestResult {
    let mut case = case()?;
    case.evidence.fenced = true;
    for index in 0..5 {
        let mut changed = case.clone();
        match index {
            0 => changed.fallback.scope.snapshot.epoch = identity(90),
            1 => changed.fallback.admitted = false,
            2 => {
                changed.fallback.binding.identity = identity(0);
                changed.authority.fallback = Some(changed.fallback.binding);
            }
            3 => {
                changed.fallback.binding.disable_verification = identity(0);
                changed.authority.fallback = Some(changed.fallback.binding);
            }
            _ => changed.authority.fallback = None,
        }
        assert_eq!(outcome(&changed), Decision::Denied(Reason::NotRoutable));
    }
    case.fallback.binding.identity = identity(91);
    case.authority.fallback = Some(case.fallback.binding);
    fallback_for(&case, Reason::NotRoutable)?;
    Ok(())
}

// A fallback runs with the adapter omitted, so a current fallback that names the
// requested manifest itself is never admitted, with either fallback kind and
// whether the adapter is routable, fenced or overridden by exact memory; the
// manifest's own fallback still takes each request as control.
#[test]
fn the_requested_manifest_and_its_parent_are_never_its_fallback() -> TestResult {
    let parent = admit(super::fixtures::edit_draft()?)?;
    let mut input = parent.bindings().clone();
    input.identity = identity(23);
    let edit = super::fixtures::edit(&mut input)?;
    edit.transcript = identity(24);
    edit.parent = Some(parent.bindings().identity);
    let revision = neural_stream_memory_ir_core::materialization::admit_revision(&parent, input)
        .map_err(|error| format!("{error:?}"))?;
    let trained = case()?;
    let revised = case_for(revision)?;
    let cases = [
        (trained.clone(), trained.manifest.bindings().identity),
        (revised.clone(), revised.manifest.bindings().identity),
        (revised, parent.bindings().identity),
    ];
    for (base, named) in cases {
        assert_ne!(base.fallback.binding.identity, named);
        let mut fenced = base.clone();
        fenced.evidence.fenced = true;
        let mut exact = base.clone();
        exact.request.exact_memory_override = true;
        assert!(matches!(outcome(&base), Decision::Adapter(_)));
        fallback_for(&fenced, Reason::NotRoutable)?;
        fallback_for(&exact, Reason::ExactMemory)?;
        for kind in [
            neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase,
        ] {
            for (state, expected) in [
                (&base, Reason::NotRoutable),
                (&fenced, Reason::NotRoutable),
                (&exact, Reason::ExactMemory),
            ] {
                let mut changed = state.clone();
                changed.fallback.binding.kind = kind;
                changed.fallback.binding.identity = named;
                changed.authority.fallback = Some(changed.fallback.binding);
                assert_eq!(outcome(&changed), Decision::Denied(expected), "{kind:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn evidence_scope_must_match_even_when_authority_scope_matches() -> TestResult {
    let mut changed = case()?;
    changed.evidence.scope.request = identity(90);
    assert_eq!(
        outcome(&changed),
        Decision::Denied(Reason::ObservationMismatch)
    );
    Ok(())
}

// A changed read-at-inference source blocks the adapter until a receipt bound to
// the current sources shows no loss against explicit memory. A receipt never
// lifts a taint, and it stops applying once the sources change again.
#[test]
fn read_at_inference_drift_routes_only_after_an_admitted_reevaluation() -> TestResult {
    let mut baseline = case()?;
    let mut input = draft()?;
    input.sources[1].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    baseline.manifest = admit(input)?;
    baseline.request.current = context(&baseline.manifest);
    assert!(matches!(outcome(&baseline), Decision::Adapter(_)));
    let mut drifted = baseline.clone();
    drifted.request.current.dependencies[1].content = identity(90);
    fallback_for(&drifted, Reason::Reevaluation)?;

    let plan = super::fixtures::reevaluate(&drifted.manifest, &drifted.request.current)?;
    let receipt = neural_stream_memory_ir_core::materialization::ReevaluationReceipt {
        identity: identity(40),
        manifest: plan.manifest(),
        sources: plan.sources().to_vec(),
        baseline: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
        baseline_identity: identity(41),
        relation: neural_stream_memory_ir_core::materialization::BaselineRelation::AtLeastAsGood,
    };
    let mut reevaluated = drifted.clone();
    reevaluated.request.reevaluation = Some(receipt.clone());
    assert!(matches!(outcome(&reevaluated), Decision::Adapter(_)));

    let mut losing = reevaluated.clone();
    losing.request.reevaluation = Some(
        neural_stream_memory_ir_core::materialization::ReevaluationReceipt {
            relation: neural_stream_memory_ir_core::materialization::BaselineRelation::Worse,
            ..receipt.clone()
        },
    );
    fallback_for(&losing, Reason::Reevaluation)?;
    let mut redrifted = reevaluated.clone();
    redrifted.request.current.dependencies[1].content = identity(91);
    fallback_for(&redrifted, Reason::Reevaluation)?;
    let mut tainted = reevaluated;
    tainted.request.current.dependencies[0].content = identity(92);
    fallback_for(&tainted, Reason::Tainted)?;
    let mut unchanged = baseline;
    unchanged.request.reevaluation = Some(receipt);
    assert!(matches!(outcome(&unchanged), Decision::Adapter(_)));
    Ok(())
}
