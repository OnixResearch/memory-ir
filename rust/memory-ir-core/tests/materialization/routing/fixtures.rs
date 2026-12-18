pub use super::fixtures::{admit, context, draft, identity, manifest, Manifest, TestResult};
pub use neural_stream_memory_ir_core::materialization::routing::*;

#[derive(Clone)]
pub struct Case {
    pub manifest: Manifest,
    pub request: Request,
    pub evidence: Evidence,
    pub authority: Authority,
    pub fallback: Fallback,
}

pub fn case() -> TestResult<Case> {
    case_for(manifest()?)
}

/// The routable fixture case for an admitted manifest.
pub fn case_for(manifest: Manifest) -> TestResult<Case> {
    let bindings = manifest.bindings();
    let scope = Scope {
        request: identity(30),
        manifest: bindings.identity,
        task: bindings.task_scope,
        input: identity(34),
        cohort: identity(35),
        budget: identity(36),
        tensor_limit_bytes: 256,
        snapshot: neural_stream_memory_ir_core::materialization::quiescence::Snapshot {
            epoch: identity(19),
            identity: identity(31),
            policy: bindings.policy,
        },
    };
    let evidence = Evidence {
        scope,
        status: neural_stream_memory_ir_core::materialization::AdapterStatus::Promoted,
        promotion: identity(32),
        verification: bindings.verification_report,
        verified: true,
        tensor: bindings.tensor,
        fenced: false,
        disable_verified: true,
    };
    let fallback = Fallback {
        scope,
        binding: bindings.fallback,
        admitted: true,
    };
    let authority = Authority {
        scope,
        decision: identity(33),
        adapter_allowed: true,
        fallback: Some(fallback.binding),
        observed_at: 10,
        current_time: 11,
        valid_until: 20,
    };
    let request = Request {
        scope,
        current: context(&manifest),
        reevaluation: None,
        exact_memory_override: false,
    };
    assert_eq!(
        request
            .current
            .coordinator
            .map(|value| value.repository_epoch),
        Some(scope.snapshot.epoch)
    );
    assert_eq!(request.current.dependencies.len(), bindings.sources.len());
    Ok(Case {
        manifest,
        request,
        evidence,
        authority,
        fallback,
    })
}

pub fn outcome(case: &Case) -> Decision {
    decide(
        &case.manifest,
        &case.request,
        case.evidence,
        case.authority,
        case.fallback,
    )
}

pub fn fallback_for(case: &Case, expected: Reason) -> TestResult {
    let result = outcome(case);
    match result {
        Decision::Fallback {
            permit,
            binding,
            reason,
        } => {
            assert_eq!(reason, expected);
            assert_eq!(permit.target(), Target::Fallback(binding));
            Ok(())
        }
        Decision::Adapter(_) | Decision::Denied(_) => {
            Err(format!("expected fallback, got {result:?}"))
        }
    }
}
