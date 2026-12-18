//! Source retraction, invalidation, disablement, and authorized rollback.

mod rollback;

type Status = neural_stream_memory_ir_core::materialization::DependencyStatus;

fn nodes(
    host: &super::super::simulator::Host,
) -> Result<Vec<neural_stream_memory_ir_contracts_core::ArtifactId>, super::super::Error> {
    let mut nodes = host
        .state
        .artifacts
        .iter()
        .map(|record| record.artifact_id.clone())
        .collect::<Vec<_>>();
    nodes.push(super::artifact_id(super::ADAPTER_ARTIFACT)?);
    nodes.push(super::artifact_id(super::SKILL_ARTIFACT)?);
    nodes.sort();
    nodes.dedup();
    Ok(nodes)
}

/// Plan the adapter's remediation after `retracted` is retracted: exactly the
/// adapter's dependencies on that artifact are observed as retracted. Return
/// the plan's causes and actions only when the adapter is tainted.
fn remediate(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
    retracted: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Option<String> {
    let case = crate::materialization::fixture::study::routing_case(
        manifest.clone(),
        crate::materialization::fixture::study::Lifecycle {
            status: neural_stream_memory_ir_core::materialization::AdapterStatus::Promoted,
            is_fenced: false,
            is_exact_memory: false,
        },
    );
    let mut current = case.request.current;
    debug_assert!(!current.dependencies.is_empty());
    for dependency in &mut current.dependencies {
        if dependency.artifact == *retracted {
            dependency.status = Status::Retracted;
        }
    }
    match neural_stream_memory_ir_core::materialization::plan_remediation(manifest, &current) {
        Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::Tainted(plan)) => {
            Some(format!(
                "causes={:?} actions={:?}",
                plan.causes(),
                plan.actions()
            ))
        }
        Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::Unchanged)
        | Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::ReevaluateOnly(
            _,
        ))
        | Err(_) => None,
    }
}

/// Retract the execution evidence source and plan every dependent consequence.
pub(super) fn invalidate(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    let retracted = super::artifact_id(super::RETRACTED_ARTIFACT)?;
    let content = run
        .context
        .evidence
        .iter()
        .find(|entry| entry.1 == super::RETRACTED_ARTIFACT)
        .map(|entry| entry.0)
        .ok_or(super::super::Error::Fixture("retracted evidence"))?;
    let plan = match neural_stream_memory_ir_planner_core::plan_invalidation(
        &nodes(host)?,
        &run.context.edges,
        &retracted,
    ) {
        Ok(plan) => plan,
        Err(error) => return Ok(super::Step::Denied(format!("invalidation:{error:?}"))),
    };
    let invalidated = plan
        .steps
        .iter()
        .map(|step| format!("{}:{:?}", step.artifact_id.as_str(), step.outcome))
        .collect::<Vec<_>>();
    let reopened = super::conflict::reopen(run, content)?;
    debug_assert!(!invalidated.is_empty());
    debug_assert!(!super::super::is_zero(content));
    let manifest = run
        .context
        .manifest
        .as_ref()
        .ok_or(super::super::Error::Fixture("adapter manifest"))?;
    let Some(remediation) = remediate(manifest, &retracted) else {
        return Ok(super::Step::Denied(
            "invalidation:adapter-not-tainted".to_string(),
        ));
    };
    if !reopened.starts_with("reopened") {
        return Ok(super::Step::Denied(format!("invalidation:{reopened}")));
    }
    let detail = format!("{} {reopened} {remediation}", invalidated.join(","));
    let output = super::super::Domain("neural-stream.pilot-invalidation.v1").named(&detail);
    run.context.remediation =
        Some(super::super::Domain("neural-stream.pilot-remediation.v1").named(&remediation));
    run.context.invalidated = invalidated;
    Ok(super::observed(
        [
            content,
            output,
            super::super::id(0x40),
            super::super::id(0x49),
        ],
        detail,
    ))
}

/// Observe quiescence disablement and the resulting fallback route.
pub(super) fn disable(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    let remediation = run
        .context
        .remediation
        .ok_or(super::super::Error::Fixture("remediation plan"))?;
    let manifest = run
        .context
        .manifest
        .clone()
        .ok_or(super::super::Error::Fixture("adapter manifest"))?;
    if run.control == super::Control::DisablementPlanOnly {
        return Ok(super::planned(remediation));
    }
    debug_assert!(!super::super::is_zero(remediation));
    debug_assert!(host.routing.is_some());
    if let Some(denial) = super::admit(run, host, "route-quiescence") {
        return Ok(super::Step::Denied(denial));
    }
    let observations = match quiesce(host, &manifest)? {
        Ok(observations) => observations,
        Err(denial) => return Ok(super::Step::Denied(denial)),
    };
    if let Some(denial) = super::admit(run, host, "fallback-inference") {
        return Ok(super::Step::Denied(denial));
    }
    let scope = host
        .routing
        .as_ref()
        .map(|facts| facts.request.scope)
        .ok_or(super::super::Error::Fixture("routing facts"))?;
    let attempt = crate::materialization::routing::execute(host, &manifest, scope);
    let (
        Some(neural_stream_memory_ir_core::materialization::routing::Decision::Fallback { .. }),
        Some(accepted),
    ) = (attempt.decision, attempt.accepted)
    else {
        return Ok(super::Step::Denied(format!(
            "disablement:{:?}",
            attempt.failure
        )));
    };
    let output = super::super::bind(
        "neural-stream.pilot-disablement.v1",
        &[
            super::super::Domain("neural-stream.pilot-quiescence.v1").named(&observations),
            accepted,
        ],
    );
    Ok(super::observed(
        [
            remediation,
            output,
            super::super::id(0x40),
            super::super::id(0x41),
        ],
        format!(
            "fenced={} disabled={} fallback={}",
            host.quiescence.fenced(),
            host.quiescence.disabled(),
            super::super::hex(accepted)
        ),
    ))
}

/// Roll the repository back to the pre-claim epoch under current authority.
///
/// A compensation for an interrupted rollback is admitted and committed under
/// its own idempotency and transaction identities, so the interrupted
/// rollback is never run again.
pub(super) fn rollback(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    if run.control == super::Control::RebuildUnauthorized {
        if let Some(denial) = super::admit(run, host, super::super::simulator::UNGRANTED_EFFECT) {
            return Ok(super::Step::Denied(denial));
        }
        host.start_trainer();
    }
    let (admitted, label) = if run.context.is_compensation {
        (
            super::admit_compensation(run, host, "repository-rollback"),
            "claim-compensation",
        )
    } else {
        (
            super::admit(run, host, "repository-rollback"),
            "claim-rollback",
        )
    };
    if let Some(denial) = admitted {
        return Ok(super::Step::Denied(denial));
    }
    let target = run
        .context
        .parent_epoch
        .ok_or(super::super::Error::Fixture("rollback target"))?;
    let (receipt, row) = match rollback::execute(
        host,
        target,
        label,
        run.control != super::Control::RollbackUnauthorized,
    )? {
        Ok(observation) => observation,
        Err(step) => return Ok(step),
    };
    run.context.rollback = Some(row);
    let output = super::super::bind(
        "neural-stream.pilot-rollback.v1",
        &[
            target.content_identity(),
            super::super::Domain("receipt").named(&receipt.receipt_blake3),
        ],
    );
    Ok(super::observed(
        [
            target.content_identity(),
            output,
            super::super::simulator::persistence::repository_policy().policy_identity,
            super::super::simulator::persistence::repository_authority().decision_identity,
        ],
        format!(
            "status={:?} rollback={}",
            receipt.status, receipt.rollback_transition
        ),
    ))
}

/// Drive every quiescence step; return the observations or the denial.
fn quiesce(
    host: &mut super::super::simulator::Host,
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
) -> Result<Result<String, String>, super::super::Error> {
    let mut session = crate::materialization::fixture::study::quiescence_session(manifest)
        .map_err(|_error| super::super::Error::Fixture("quiescence session"))?;
    while !session.is_complete() {
        let attempt = host.quiescence_step(&session);
        if let Some(failure) = attempt.failure {
            return Ok(Err(format!("disablement:{failure:?}")));
        }
        session = attempt.state;
    }
    debug_assert!(session.is_complete());
    debug_assert!(host.quiescence.disabled() > 0);
    Ok(Ok(format!("{:?}", session.observations())))
}

#[cfg(test)]
mod tests {
    #[test]
    // Invalidation details and the retained context contain the same exact closure.
    fn invalidation_retains_its_reported_closure() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Invalidation,
        )?;
        let row = run
            .rows
            .iter()
            .find(|row| row.stage == "Invalidation")
            .ok_or(crate::pilot::Error::Fixture("invalidation stage row"))?;
        let reported = row
            .detail
            .split_whitespace()
            .next()
            .ok_or(crate::pilot::Error::Fixture("invalidation closure"))?;
        assert_eq!(run.context.invalidated.join(","), reported);
        Ok(())
    }

    #[test]
    // Quiescence records the fence, disablement, and fallback observations as route changes.
    fn disablement_counts_each_quiescence_transition() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let _run = crate::pilot::run_until(
            &mut root,
            super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Disablement,
        )?;
        assert_eq!(root.host.effects.route_change_count, 3);
        Ok(())
    }

    #[test]
    // The adapter is tainted through its dependency on the retracted evidence alone.
    fn invalidation_taints_the_adapter_through_the_retracted_evidence()
    -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Invalidation,
        )?;
        let row = run
            .rows
            .iter()
            .find(|row| row.stage == "Invalidation")
            .ok_or(crate::pilot::Error::Fixture("invalidation stage row"))?;
        assert_eq!(
            row.detail.split_once(" causes=").map(|parts| parts.1),
            Some(
                "[SourceNotAdmitted(ArtifactId(\"evidence-execution\"))] \
                 actions=[BlockNewRoutes, DisableAdapter, ReevaluateEvidence, Rebuild]"
            )
        );
        Ok(())
    }

    #[test]
    // Remediation marks exactly the adapter's dependency on the retracted artifact.
    fn remediation_marks_only_the_retracted_dependency() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Skill,
        )?;
        let manifest = run
            .context
            .manifest
            .as_ref()
            .ok_or(crate::pilot::Error::Fixture("adapter manifest"))?;
        assert_eq!(
            super::remediate(
                manifest,
                &super::super::artifact_id("evidence-observation")?
            ),
            Some(
                "causes=[SourceNotAdmitted(ArtifactId(\"evidence-observation\"))] \
                 actions=[BlockNewRoutes, DisableAdapter, ReevaluateEvidence, Rebuild]"
                    .to_string()
            )
        );
        assert_eq!(
            super::remediate(manifest, &super::super::artifact_id("source-baseline")?),
            None
        );
        Ok(())
    }

    #[test]
    // An adapter that does not depend on the retracted evidence is not tainted by it.
    fn invalidation_refuses_an_adapter_independent_of_the_retraction()
    -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let mut run = crate::pilot::run_until(
            &mut root,
            super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Skill,
        )?;
        run.context.manifest = Some(
            crate::materialization::fixture::study::manifest()
                .map_err(|_error| crate::pilot::Error::Fixture("study manifest"))?,
        );
        let is_bound = run.step(
            &mut root.host,
            neural_stream_memory_ir_core::pilot::Stage::Invalidation,
        )?;
        assert!(!is_bound);
        assert_eq!(
            run.denial,
            Some((
                neural_stream_memory_ir_core::pilot::Stage::Invalidation,
                "invalidation:adapter-not-tainted".to_string()
            ))
        );
        Ok(())
    }
}
