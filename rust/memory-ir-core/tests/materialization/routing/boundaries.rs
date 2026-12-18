use super::route_fixtures::*;

#[test]
fn missing_scope_fields_and_inconsistent_policy_or_epoch_fail_closed() -> TestResult {
    let baseline = case()?;
    assert!(matches!(outcome(&baseline), Decision::Adapter(_)));
    for index in 0..12 {
        let mut changed = baseline.clone();
        let scope = &mut changed.request.scope;
        match index {
            0 => scope.request = identity(0),
            1 => scope.manifest = identity(0),
            2 => scope.snapshot.epoch = identity(0),
            3 => scope.snapshot.identity = identity(0),
            4 => scope.snapshot.policy = identity(0),
            5 => scope.task = identity(0),
            6 => scope.input = identity(0),
            7 => scope.cohort = identity(0),
            8 => scope.budget = identity(0),
            9 => scope.snapshot.policy = identity(90),
            10 => scope.snapshot.epoch = identity(90),
            _ => scope.tensor_limit_bytes = 0,
        }
        assert_eq!(outcome(&changed), Decision::Denied(Reason::InvalidScope));
    }
    Ok(())
}

#[test]
fn current_policy_and_task_changes_do_not_inherit_promotion() -> TestResult {
    let mut changed = case()?;
    assert!(matches!(outcome(&changed), Decision::Adapter(_)));
    changed.request.current.policy = identity(90);
    changed.request.scope.snapshot.policy = identity(90);
    changed.evidence.scope = changed.request.scope;
    changed.authority.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    fallback_for(&changed, Reason::Tainted)?;
    changed.request.scope.task = identity(91);
    changed.evidence.scope = changed.request.scope;
    changed.authority.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    fallback_for(&changed, Reason::WrongTask)?;
    changed.request.exact_memory_override = true;
    changed.authority.adapter_allowed = false;
    changed.fallback.binding.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    changed.authority.fallback = Some(changed.fallback.binding);
    assert_eq!(outcome(&changed), Decision::Denied(Reason::AuthorityDenied));
    Ok(())
}

#[test]
fn tensor_size_is_admitted_before_loading() -> TestResult {
    let mut changed = case()?;
    assert!(matches!(outcome(&changed), Decision::Adapter(_)));
    changed.request.scope.tensor_limit_bytes = 63;
    changed.authority.scope = changed.request.scope;
    changed.evidence.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    fallback_for(&changed, Reason::NotRoutable)?;
    assert_eq!(changed.manifest.bindings().tensor.bytes, 64);
    changed.request.scope.tensor_limit_bytes = 64;
    changed.authority.scope = changed.request.scope;
    changed.evidence.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    assert!(matches!(outcome(&changed), Decision::Adapter(_)));
    Ok(())
}

#[test]
fn healthy_adapter_still_requires_its_exact_current_fallback() -> TestResult {
    let baseline = case()?;
    assert!(matches!(outcome(&baseline), Decision::Adapter(_)));
    for index in 0..3 {
        let mut changed = baseline.clone();
        match index {
            0 => changed.fallback.admitted = false,
            1 => changed.authority.fallback = None,
            _ => changed.fallback.scope.input = identity(90),
        }
        assert_eq!(outcome(&changed), Decision::Denied(Reason::NotRoutable));
    }
    let mut changed = baseline.clone();
    changed.fallback.binding.identity = identity(90);
    changed.authority.fallback = Some(changed.fallback.binding);
    fallback_for(&changed, Reason::NotRoutable)?;
    Ok(())
}

#[test]
fn scope_manifest_must_equal_the_nonzero_manifest_identity() -> TestResult {
    let mut changed = case()?;
    changed.request.scope.manifest = identity(90);
    changed.authority.scope = changed.request.scope;
    changed.evidence.scope = changed.request.scope;
    changed.fallback.scope = changed.request.scope;
    assert_eq!(outcome(&changed), Decision::Denied(Reason::InvalidScope));
    Ok(())
}

#[test]
fn authority_expires_at_the_exact_exclusive_boundary() -> TestResult {
    let mut changed = case()?;
    changed.authority.current_time = changed.authority.valid_until;
    changed.authority.observed_at = changed.authority.current_time;
    assert_eq!(outcome(&changed), Decision::Denied(Reason::AuthorityDenied));
    Ok(())
}

// Authority observed at the decision instant is current; one observed later is not.
#[test]
fn authority_observed_at_the_decision_instant_is_current() -> TestResult {
    let mut changed = case()?;
    changed.authority.observed_at = changed.authority.current_time;
    assert!(matches!(outcome(&changed), Decision::Adapter(_)));
    changed.authority.observed_at = changed.authority.current_time + 1;
    assert_eq!(outcome(&changed), Decision::Denied(Reason::AuthorityDenied));
    Ok(())
}

#[test]
fn returned_outputs_cannot_change_target_or_cross_expiry() -> TestResult {
    let mut case = case()?;
    let Decision::Adapter(permit) = outcome(&case) else {
        return Err("missing permit".into());
    };
    let good = Observation {
        permit,
        receipt: identity(70),
        candidate: identity(71),
        admitted_at: 11,
    };
    assert_eq!(observe(permit, good), Ok(identity(71)));
    for index in 0..4 {
        let mut changed = good;
        match index {
            0 => changed.receipt = identity(0),
            1 => changed.candidate = identity(0),
            2 => changed.admitted_at = 10,
            _ => changed.admitted_at = 20,
        }
        assert_eq!(observe(permit, changed), Err(Reason::ObservationMismatch));
    }
    case.evidence.fenced = true;
    let Decision::Fallback { permit: other, .. } = outcome(&case) else {
        return Err("missing fallback".into());
    };
    assert_eq!(observe(other, good), Err(Reason::ObservationMismatch));
    Ok(())
}
