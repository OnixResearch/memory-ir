use super::route_fixture::*;

#[test]
fn inference_and_fallback_are_separate_targets_with_fresh_checks() -> TestResult {
    let manifest = manifest()?;
    let mut host = host(&manifest);
    let scope = host.facts.request.scope;
    let first = execute(&mut host, &manifest, scope);
    assert_eq!(first.failure, None);
    assert_eq!(first.accepted, Some(id(39)));
    assert_eq!(
        host.attempts[0].target(),
        Target::Adapter(manifest.bindings().tensor)
    );
    host.facts.evidence.fenced = true;
    let second = execute(&mut host, &manifest, scope);
    assert_eq!(second.failure, None);
    assert_eq!(
        host.attempts[1].target(),
        Target::Fallback(manifest.bindings().fallback)
    );
    host.facts.authority.current_time = 20;
    let third = execute(&mut host, &manifest, scope);
    assert_eq!(
        third.failure,
        Some(Failure::Denied(Reason::AuthorityDenied))
    );
    assert_eq!(
        (host.context_calls, host.attempts.len(), host.effects),
        (3, 2, 2)
    );
    Ok(())
}

#[test]
fn denied_or_rebound_context_causes_no_inference_effect() -> TestResult {
    let manifest = manifest()?;
    for index in 0..5 {
        let mut host = host(&manifest);
        let scope = host.facts.request.scope;
        match index {
            0 => host.context_failure = Some(PortFailure::Unavailable),
            1 => {
                host.facts.authority.adapter_allowed = false;
                host.facts.authority.fallback = None;
            }
            2 => host.facts.request.scope.input = id(90),
            3 => host.facts.evidence.scope.snapshot.identity = id(90),
            _ => {
                host.facts.evidence.status =
                    neural_stream_memory_ir_core::materialization::AdapterStatus::TrainedUnverified;
                host.facts.fallback.admitted = false;
            }
        }
        let attempt = execute(&mut host, &manifest, scope);
        assert!(attempt.failure.is_some());
        assert_eq!(attempt.accepted, None);
        assert!(host.attempts.is_empty());
        assert_eq!(host.effects, 0);
    }
    Ok(())
}

#[test]
fn revocation_timeouts_and_cancellation_never_retry_or_invent_success() -> TestResult {
    let manifest = manifest()?;
    for error in [
        PortFailure::AuthorityRevoked,
        PortFailure::Timeout,
        PortFailure::Cancelled,
    ] {
        let mut host = host(&manifest);
        let scope = host.facts.request.scope;
        host.effect_failure = Some(error);
        let attempt = execute(&mut host, &manifest, scope);
        assert_eq!(attempt.failure, Some(Failure::EffectUnknown(error)));
        assert_eq!(attempt.returned, None);
        assert_eq!(attempt.accepted, None);
        assert_eq!((host.attempts.len(), host.effects), (1, 0));
    }
    Ok(())
}

#[test]
fn corrupt_results_remain_visible_but_cannot_become_accepted_output() -> TestResult {
    let manifest = manifest()?;
    let mut host = host(&manifest);
    host.corrupt = true;
    let scope = host.facts.request.scope;
    let attempt = execute(&mut host, &manifest, scope);
    assert_eq!(attempt.failure, Some(Failure::RejectedObservation));
    assert!(attempt.returned.is_some());
    assert_eq!(attempt.accepted, None);
    assert_eq!(host.effects, 1);
    Ok(())
}
