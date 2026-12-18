/// Decide from complete current observations, never from successful loading.
// r[impl parametric_memory.routing]
// r[impl parametric_memory.coordinator]
pub fn decide(
    manifest: &super::super::AdapterManifest,
    request: &super::Request,
    evidence: super::Evidence,
    authority: super::Authority,
    fallback: super::Fallback,
) -> super::Decision {
    if let Err(reason) = validate_scope(manifest, request) {
        return super::Decision::Denied(reason);
    }
    if authority.scope != request.scope || evidence.scope != request.scope {
        return super::Decision::Denied(super::Reason::ObservationMismatch);
    }
    if let Err(reason) = validate_authority(authority) {
        return super::Decision::Denied(reason);
    }
    let permit = super::Permit {
        scope: request.scope,
        decision: authority.decision,
        valid_until: authority.valid_until,
        not_before: authority.current_time,
        target: super::Target::Adapter(manifest.bindings().tensor),
    };
    debug_assert_eq!(permit.scope, evidence.scope);
    debug_assert!(permit.not_before < permit.valid_until);
    let admission = admit_adapter(manifest, request, evidence, authority);
    let fallback = admit_fallback(manifest, request, authority, fallback);
    if admission.is_ok() && fallback == Ok(manifest.bindings().fallback) {
        return super::Decision::Adapter(permit);
    }
    let reason = admission.err().unwrap_or(super::Reason::NotRoutable);
    match fallback {
        Ok(binding) => {
            let permit = super::Permit {
                target: super::Target::Fallback(binding),
                ..permit
            };
            super::Decision::Fallback {
                permit,
                binding,
                reason,
            }
        }
        Err(_) => super::Decision::Denied(reason),
    }
}

fn validate_scope(
    manifest: &super::super::AdapterManifest,
    request: &super::Request,
) -> Result<(), super::Reason> {
    let scope = request.scope;
    let identities = [
        scope.request,
        scope.manifest,
        scope.snapshot.epoch,
        scope.snapshot.identity,
        scope.snapshot.policy,
        scope.task,
        scope.input,
        scope.cohort,
        scope.budget,
    ];
    debug_assert_eq!(identities.len(), 9);
    debug_assert!(!manifest.bindings().sources.is_empty());
    for identity in identities {
        super::super::admission::required(identity, "scope")
            .map_err(|_| super::Reason::InvalidScope)?;
    }
    if scope.tensor_limit_bytes == 0 {
        return Err(super::Reason::InvalidScope);
    }
    if scope.manifest != manifest.bindings().identity
        || request.current.policy != scope.snapshot.policy
        || request
            .current
            .coordinator
            .is_some_and(|coordinator| coordinator.repository_epoch != scope.snapshot.epoch)
    {
        return Err(super::Reason::InvalidScope);
    }
    Ok(())
}

fn validate_authority(authority: super::Authority) -> Result<(), super::Reason> {
    super::super::admission::required(authority.decision, "authority")
        .map_err(|_| super::Reason::AuthorityDenied)?;
    if authority.observed_at > authority.current_time
        || authority.current_time >= authority.valid_until
    {
        return Err(super::Reason::AuthorityDenied);
    }
    Ok(())
}

fn admit_adapter(
    manifest: &super::super::AdapterManifest,
    request: &super::Request,
    evidence: super::Evidence,
    authority: super::Authority,
) -> Result<(), super::Reason> {
    debug_assert_eq!(manifest.bindings().identity, request.scope.manifest);
    debug_assert_eq!(evidence.scope, authority.scope);
    if !authority.adapter_allowed {
        return Err(super::Reason::AuthorityDenied);
    }
    if request.exact_memory_override {
        return Err(super::Reason::ExactMemory);
    }
    if manifest.bindings().task_scope != request.scope.task {
        return Err(super::Reason::WrongTask);
    }
    admit_remediation(manifest, request)?;
    let bindings = manifest.bindings();
    let is_routable = bindings.tensor.bytes <= request.scope.tensor_limit_bytes
        && evidence.status == super::super::AdapterStatus::Promoted
        && evidence.promotion.digest_bytes() != [0; 32]
        && evidence.verification == bindings.verification_report
        && evidence.verified
        && evidence.tensor == bindings.tensor
        && !evidence.fenced
        && evidence.disable_verified;
    if is_routable {
        Ok(())
    } else {
        Err(super::Reason::NotRoutable)
    }
}

fn admit_remediation(
    manifest: &super::super::AdapterManifest,
    request: &super::Request,
) -> Result<(), super::Reason> {
    let remediation = super::super::plan_remediation(manifest, &request.current)
        .map_err(|_| super::Reason::Tainted)?;
    match remediation {
        super::super::RemediationDecision::Unchanged => Ok(()),
        super::super::RemediationDecision::ReevaluateOnly(plan) => {
            let is_reevaluated = request
                .reevaluation
                .as_ref()
                .is_some_and(|receipt| super::super::admit_reevaluation(&plan, receipt).is_ok());
            if is_reevaluated {
                Ok(())
            } else {
                Err(super::Reason::Reevaluation)
            }
        }
        super::super::RemediationDecision::Tainted(_) => Err(super::Reason::Tainted),
    }
}

fn admit_fallback(
    manifest: &super::super::AdapterManifest,
    request: &super::Request,
    authority: super::Authority,
    fallback: super::Fallback,
) -> Result<super::super::FallbackBinding, super::Reason> {
    let reason = super::Reason::NotRoutable;
    let binding = fallback.binding;
    super::super::admission::required(binding.identity, "fallback").map_err(|_| reason)?;
    super::super::admission::required(binding.disable_verification, "disable")
        .map_err(|_| reason)?;
    let is_admitted = fallback.scope == request.scope
        && !names_adapter(manifest, binding.identity)
        && fallback.admitted
        && authority.fallback == Some(binding)
        && (!request.exact_memory_override
            || binding.kind == super::super::FallbackKind::ExplicitMemory);
    if !is_admitted {
        return Err(reason);
    }
    debug_assert_eq!(request.scope, fallback.scope);
    debug_assert!(!names_adapter(manifest, binding.identity));
    debug_assert_eq!(authority.fallback, Some(binding));
    Ok(binding)
}

/// A fallback runs with the adapter omitted, so it may name neither the
/// requested manifest nor the direct edit that manifest revises.
fn names_adapter(
    manifest: &super::super::AdapterManifest,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> bool {
    let bindings = manifest.bindings();
    let parent = match &bindings.derivation {
        super::super::Derivation::DirectEdit(edit) => edit.parent,
        super::super::Derivation::Trained(_) => None,
    };
    identity == bindings.identity || parent == Some(identity)
}
