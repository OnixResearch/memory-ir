//! Prerequisite route gating before any destructive effect.
//!
//! Dependent routes are fenced and disabled before a destructive purge is
//! planned. A subject whose fence is not observed is never disabled, and a
//! fence or disable whose port call fails, or whose observation names no
//! adapter or the all-zero absent record, is recorded as unobserved.

/// One subject that must be fenced and disabled before a purge.
struct Gated {
    class: &'static str,
    subject: super::ports::Subject,
}

/// Effect labels for one planned operation.
pub(super) struct Step {
    pub class: &'static str,
    pub label: String,
    pub action: &'static str,
}

/// Fence and disable every blocking subject, then report a blocked purge.
pub(super) fn remediate<Host>(
    host: &mut Host,
    request: &super::flow::Request,
    plan: &neural_stream_memory_ir_core::retention::PendingRemediation,
) -> Result<super::flow::Application, super::Failure>
where
    Host: super::ports::RouteFencePort + super::ports::DisablePort,
{
    let Some(authority) = request.facts.authority else {
        return Err(super::Failure::ObservationMismatch);
    };
    let mut application = super::flow::blank(
        super::evidence::Status::PurgeBlocked,
        "remediation-required",
        None,
        Some("retained"),
    );
    let max_subjects = plan.derivatives.len().saturating_add(plan.dependents.len());
    let mut gated: Vec<Gated> = Vec::with_capacity(max_subjects);
    for derivative in &plan.derivatives {
        gated.push(Gated {
            class: "derivative",
            subject: super::ports::Subject {
                label: format!("derivative:{}", super::evidence::identity_hex(*derivative)),
                authority_decision: authority.decision_identity,
            },
        });
    }
    for dependent in &plan.dependents {
        gated.push(Gated {
            class: "dependent",
            subject: super::ports::Subject {
                label: format!("dependent:{}", dependent.artifact_id.as_str()),
                authority_decision: authority.decision_identity,
            },
        });
    }
    application.unresolved = Vec::with_capacity(max_subjects);
    for item in &gated {
        application.unresolved.push(item.subject.label.clone());
        fence_and_disable(host, item, &mut application)?;
    }
    debug_assert!(application.effects.len() <= max_subjects.saturating_mul(2));
    debug_assert!(!application.is_payload_deleted);
    Ok(application)
}

fn fence_and_disable<Host>(
    host: &mut Host,
    item: &Gated,
    application: &mut super::flow::Application,
) -> Result<(), super::Failure>
where
    Host: super::ports::RouteFencePort + super::ports::DisablePort,
{
    debug_assert!(!item.subject.label.is_empty());
    debug_assert!(!application.is_payload_deleted);
    let label = item.subject.label.clone();
    // A port call that fails observes nothing, so its step stays unobserved
    // exactly like a fence or disable the adapter reports not holding. The
    // remediation is still recorded, and an exact retry replays it instead of
    // fencing or disabling again.
    let fence = host.fence_routes(&item.subject).ok();
    if fence
        .as_ref()
        .is_some_and(|observed| observed.label != label)
    {
        return Err(super::Failure::ObservationMismatch);
    }
    // An observation that names no adapter is attributed to none, so it
    // observes nothing, as a port call that fails does.
    let fence = fence.filter(|observed| !observed.adapter_identity.is_empty());
    // A fence or disable naming the all-zero absent record names no record,
    // so it observes nothing, like one the adapter reports not holding.
    let is_fenced = fence.as_ref().is_some_and(|observed| {
        observed.is_fenced && observed.fence_identity.digest_bytes() != [0; 32]
    });
    application.effects.push(step_effect(
        Step {
            class: item.class,
            label: label.clone(),
            action: "block-new-routes",
        },
        fence.map(|observed| observed.adapter_identity),
        is_fenced,
    ));
    if is_fenced {
        application.is_route_fenced = true;
    } else {
        application.unobserved.push(format!("{label}:fence"));
        return Ok(());
    }
    let disable = host.disable_subject(&item.subject).ok();
    if disable
        .as_ref()
        .is_some_and(|observed| observed.label != label)
    {
        return Err(super::Failure::ObservationMismatch);
    }
    let disable = disable.filter(|observed| !observed.adapter_identity.is_empty());
    let is_disabled = disable.as_ref().is_some_and(|observed| {
        observed.is_disabled && observed.disable_identity.digest_bytes() != [0; 32]
    });
    application.effects.push(step_effect(
        Step {
            class: item.class,
            label: label.clone(),
            action: "disable-subject",
        },
        disable.map(|observed| observed.adapter_identity),
        is_disabled,
    ));
    if is_disabled {
        application.is_adapter_disabled = true;
    } else {
        application.unobserved.push(format!("{label}:disable"));
    }
    Ok(())
}

/// Build one gate effect from an observed step result.
pub(super) fn step_effect(
    step: Step,
    adapter_identity: Option<String>,
    is_observed: bool,
) -> super::evidence::Effect {
    super::evidence::Effect {
        class: step.class,
        subject: step.label,
        action: step.action,
        adapter_identity,
        outcome: if is_observed {
            "observed"
        } else {
            "unobserved"
        },
        is_observed,
    }
}

#[cfg(test)]
mod tests {
    fn pending_facts()
    -> Result<neural_stream_memory_ir_core::retention::Request, crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.derivatives = vec![super::super::fixture::test_support::active_derivative(0x81)];
        facts.dependents = vec![super::super::fixture::test_support::pending_dependent()?];
        Ok(facts)
    }

    #[test]
    // Pin every derivative and dependent fence/disable step and its observed receipt fields.
    fn remediation_records_each_subject_and_observed_step() -> Result<(), crate::retention::Failure>
    {
        let facts = pending_facts()?;
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remediate(&mut host, &request, &plan)?;
        let derivative = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        let dependent = "dependent:artifact:image:task";
        assert_eq!(
            application.unresolved,
            [derivative.clone(), dependent.to_string()]
        );
        assert_eq!(application.unresolved.capacity(), 2);
        assert_eq!(host.fence_calls, 2);
        assert_eq!(host.disable_calls, 2);
        assert_eq!(application.effects.len(), 4);
        assert_eq!(
            application
                .effects
                .iter()
                .map(|effect| (
                    effect.subject.as_str(),
                    effect.action,
                    effect.outcome,
                    effect.is_observed
                ))
                .collect::<Vec<_>>(),
            [
                (derivative.as_str(), "block-new-routes", "observed", true),
                (derivative.as_str(), "disable-subject", "observed", true),
                (dependent, "block-new-routes", "observed", true),
                (dependent, "disable-subject", "observed", true),
            ]
        );
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, true)
        );
        Ok(())
    }

    /// Name each remediation effect by subject, step, adapter, outcome, and observation.
    fn steps(
        application: &super::super::flow::Application,
    ) -> Vec<(&str, &'static str, Option<&str>, &'static str, bool)> {
        application
            .effects
            .iter()
            .map(|effect| {
                (
                    effect.subject.as_str(),
                    effect.action,
                    effect.adapter_identity.as_deref(),
                    effect.outcome,
                    effect.is_observed,
                )
            })
            .collect()
    }

    #[test]
    // Pin that a failed route-fence call is recorded as an unobserved fence for every subject,
    // with no adapter and no disable call, and reject a misbound fence observation.
    fn fence_failure_is_not_ignored() -> Result<(), crate::retention::Failure> {
        let facts = pending_facts()?;
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            fence_failure: Some(crate::materialization::PortFailure::MissingCapability),
            ..Default::default()
        };

        let application = super::remediate(&mut host, &request, &plan)?;
        let derivative = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        let dependent = "dependent:artifact:image:task";
        assert_eq!(
            steps(&application),
            [
                (
                    derivative.as_str(),
                    "block-new-routes",
                    None,
                    "unobserved",
                    false
                ),
                (dependent, "block-new-routes", None, "unobserved", false),
            ]
        );
        assert_eq!(
            application.unobserved,
            [format!("{derivative}:fence"), format!("{dependent}:fence")]
        );
        assert_eq!((host.fence_calls, host.disable_calls), (2, 0));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (false, false)
        );

        let mut mismatched_host = crate::retention::test_support::Host {
            fence_label_matches: false,
            ..Default::default()
        };
        let result = super::remediate(&mut mismatched_host, &request, &plan);
        let failure = crate::retention::test_support::expect_failure(
            result,
            "misbound fence observation must be refused",
        );
        assert_eq!(
            crate::retention::test_support::failure_name(&failure),
            "ObservationMismatch"
        );
        Ok(())
    }

    #[test]
    // Pin that an unobserved fence remains explicit and prevents a disable call.
    fn unobserved_fence_is_reported_without_disabling() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.derivatives = vec![super::super::fixture::test_support::active_derivative(0x81)];
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            is_fenced: false,
            ..Default::default()
        };

        let application = super::remediate(&mut host, &request, &plan)?;
        let label = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        assert_eq!(application.unobserved, [format!("{label}:fence")]);
        assert_eq!(host.disable_calls, 0);
        assert_eq!((application.is_route_fenced,), (false,));
        assert_eq!(application.effects.len(), 1);
        assert_eq!(application.effects[0].subject, label);
        assert_eq!((application.effects[0].is_observed,), (false,));
        Ok(())
    }

    #[test]
    // Pin that a fence or disable observation naming the all-zero absent record observes
    // nothing: an absent fence record leaves the fence unobserved and the subject undisabled,
    // and an absent disable record leaves the disable unobserved. A record identity whose only
    // nonzero byte is its last names a record, so both steps are observed.
    fn absent_fence_or_disable_record_is_not_observed() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.derivatives = vec![super::super::fixture::test_support::active_derivative(0x81)];
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let label = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        let absent = crate::retention::test_support::identity(0);
        let mut last = [0; 32];
        last[31] = 1;
        let named = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(last);

        let mut host = crate::retention::test_support::Host {
            fence_identity: named,
            disable_identity: named,
            ..Default::default()
        };
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [
                (
                    label.as_str(),
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (
                    label.as_str(),
                    "disable-subject",
                    Some("test.disable"),
                    "observed",
                    true
                ),
            ]
        );
        assert_eq!(application.unobserved, Vec::<String>::new());
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, true)
        );

        let mut host = crate::retention::test_support::Host {
            fence_identity: absent,
            ..Default::default()
        };
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [(
                label.as_str(),
                "block-new-routes",
                Some("test.fence"),
                "unobserved",
                false
            )]
        );
        assert_eq!(application.unobserved, [format!("{label}:fence")]);
        assert_eq!((host.fence_calls, host.disable_calls), (1, 0));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (false, false)
        );

        let mut host = crate::retention::test_support::Host {
            disable_identity: absent,
            ..Default::default()
        };
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [
                (
                    label.as_str(),
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (
                    label.as_str(),
                    "disable-subject",
                    Some("test.disable"),
                    "unobserved",
                    false
                ),
            ]
        );
        assert_eq!(application.unobserved, [format!("{label}:disable")]);
        assert_eq!((host.fence_calls, host.disable_calls), (1, 1));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, false)
        );
        Ok(())
    }

    #[test]
    // Pin that a fence or disable observation naming no adapter observes nothing: its step is
    // recorded unobserved with no adapter, as a failed port call's is, and a subject whose fence
    // is unobserved is not disabled. Named adapters' steps are observed.
    fn fence_or_disable_naming_no_adapter_is_not_observed() -> Result<(), crate::retention::Failure>
    {
        let mut facts = crate::retention::test_support::facts();
        facts.derivatives = vec![super::super::fixture::test_support::active_derivative(0x81)];
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let label = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );

        let mut host = crate::retention::test_support::Host::default();
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [
                (
                    label.as_str(),
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (
                    label.as_str(),
                    "disable-subject",
                    Some("test.disable"),
                    "observed",
                    true
                ),
            ]
        );

        let mut host = crate::retention::test_support::Host {
            fence_adapter: "",
            ..Default::default()
        };
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [(
                label.as_str(),
                "block-new-routes",
                None,
                "unobserved",
                false
            )]
        );
        assert_eq!(application.unobserved, [format!("{label}:fence")]);
        assert_eq!((host.fence_calls, host.disable_calls), (1, 0));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (false, false)
        );

        let mut host = crate::retention::test_support::Host {
            disable_adapter: "",
            ..Default::default()
        };
        let application = super::remediate(&mut host, &request, &plan)?;
        assert_eq!(
            steps(&application),
            [
                (
                    label.as_str(),
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (label.as_str(), "disable-subject", None, "unobserved", false),
            ]
        );
        assert_eq!(application.unobserved, [format!("{label}:disable")]);
        assert_eq!((host.fence_calls, host.disable_calls), (1, 1));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, false)
        );
        Ok(())
    }

    #[test]
    // Pin that a failed disable call after an observed fence is recorded as an unobserved
    // disable for every subject, and reject a misbound disable observation after fencing.
    fn disable_failure_is_not_ignored() -> Result<(), crate::retention::Failure> {
        let facts = pending_facts()?;
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            disable_failure: Some(crate::materialization::PortFailure::Unavailable),
            ..Default::default()
        };

        let application = super::remediate(&mut host, &request, &plan)?;
        let derivative = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        let dependent = "dependent:artifact:image:task";
        assert_eq!(
            steps(&application),
            [
                (
                    derivative.as_str(),
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (
                    derivative.as_str(),
                    "disable-subject",
                    None,
                    "unobserved",
                    false
                ),
                (
                    dependent,
                    "block-new-routes",
                    Some("test.fence"),
                    "observed",
                    true
                ),
                (dependent, "disable-subject", None, "unobserved", false),
            ]
        );
        assert_eq!(
            application.unobserved,
            [
                format!("{derivative}:disable"),
                format!("{dependent}:disable")
            ]
        );
        assert_eq!((host.fence_calls, host.disable_calls), (2, 2));
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, false)
        );

        let mut mismatched_host = crate::retention::test_support::Host {
            disable_label_matches: false,
            ..Default::default()
        };
        let result = super::remediate(&mut mismatched_host, &request, &plan);
        let failure = crate::retention::test_support::expect_failure(
            result,
            "misbound disable observation must be refused",
        );
        assert_eq!(
            crate::retention::test_support::failure_name(&failure),
            "ObservationMismatch"
        );
        Ok(())
    }

    #[test]
    // Pin an unobserved disable result without claiming the subject is disabled.
    fn unobserved_disable_is_reported() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.derivatives = vec![super::super::fixture::test_support::active_derivative(0x81)];
        let plan = crate::retention::test_support::remediation_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            is_disabled: false,
            ..Default::default()
        };

        let application = super::remediate(&mut host, &request, &plan)?;
        let label = format!(
            "derivative:{}",
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x81))
        );
        assert_eq!(application.unobserved, [format!("{label}:disable")]);
        assert_eq!(
            (application.is_route_fenced, application.is_adapter_disabled),
            (true, false)
        );
        assert_eq!(application.effects.len(), 2);
        assert_eq!(application.effects[1].subject, label);
        assert_eq!((application.effects[1].is_observed,), (false,));
        Ok(())
    }
}
