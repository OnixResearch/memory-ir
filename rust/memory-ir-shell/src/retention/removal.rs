//! Per-location removal effects and observed outcome accounting.
//!
//! Every location reports only its own observed outcome. An unenumerated,
//! unavailable, uncertain, or failed location, or one whose outcome names no
//! adapter, never becomes a successful deletion and is named in the receipt.

/// Remove or purge every enumerated location and record observed outcomes,
/// with the holds the decision released.
pub(super) fn remove<Host>(
    host: &mut Host,
    _request: &super::flow::Request,
    plan: &neural_stream_memory_ir_core::retention::PurgePlan,
) -> Result<super::flow::Application, super::Failure>
where
    Host: super::ports::RemovalPort,
{
    let is_eviction = matches!(
        plan.state,
        neural_stream_memory_ir_core::retention::DeletionState::Evicted
    );
    let decision = if is_eviction { "evict" } else { "purge" };
    // A purge or an eviction stays incomplete until its complete, nonempty
    // inventory has every location observed removed; see is_complete below.
    let mut application = super::flow::blank(
        super::evidence::Status::DeletionIncomplete,
        decision,
        None,
        Some(super::labels::lifecycle_label(plan.state)),
    );
    application.released_holds = plan.released_holds.clone();
    application.effects = Vec::with_capacity(
        plan.locations
            .len()
            .saturating_add(plan.derivatives.len())
            .saturating_add(plan.approved_dependents.len()),
    );
    application.unobserved = Vec::with_capacity(plan.locations.len());
    application.unresolved = Vec::with_capacity(
        plan.derivatives
            .len()
            .saturating_add(plan.approved_dependents.len()),
    );
    for location in &plan.locations {
        let effect = remove_one(host, plan, location)?;
        if !effect.is_observed {
            application.unobserved.push(effect.subject.clone());
        }
        application.effects.push(effect);
    }
    if !plan.is_inventory_complete && application.unobserved.is_empty() && !is_eviction {
        application
            .unresolved
            .push("location-inventory-incomplete".to_string());
    }
    let is_complete = plan.is_inventory_complete
        && !plan.locations.is_empty()
        && application.unobserved.is_empty();
    application.is_deletion_complete = is_complete;
    application.is_cache_evicted = is_complete && is_eviction;
    application.is_payload_deleted = is_complete && !is_eviction;
    record_derivatives(plan, &mut application);
    record_approved_dependents(plan, &mut application);
    if is_complete {
        application.status = if is_eviction {
            super::evidence::Status::CacheEvicted
        } else {
            super::evidence::Status::PayloadPurged
        };
        // Only now does the tombstone stand in place of the payload. A purge
        // plan carries one and an eviction plan none.
        application.tombstone = plan.tombstone.clone();
    }
    debug_assert!(!(application.is_payload_deleted && application.is_cache_evicted));
    debug_assert!(
        application.effects.len()
            <= plan
                .locations
                .len()
                .saturating_add(plan.derivatives.len())
                .saturating_add(plan.approved_dependents.len())
    );
    Ok(application)
}

fn remove_one<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_core::retention::PurgePlan,
    location: &neural_stream_memory_ir_core::retention::LocationPlan,
) -> Result<super::evidence::Effect, super::Failure>
where
    Host: super::ports::RemovalPort,
{
    let label = format!(
        "{}:{}",
        super::labels::location_label(location.class),
        super::evidence::identity_hex(location.location_identity)
    );
    let action = super::labels::action_label(location.action);
    if !location.observed {
        return Ok(unobserved_effect(
            super::gate::Step {
                class: "location",
                label,
                action,
            },
            "unenumerated",
        ));
    }
    let request = super::ports::DeletionRequest {
        artifact_id: plan.artifact_id.clone(),
        content_identity: location.content_identity,
        location_identity: location.location_identity,
        location_class: location.class,
        action: location.action,
        authority_decision: plan.authority_decision,
    };
    let observed = match host.remove_location(&request) {
        Ok(value) => value,
        Err(failure) => super::ports::RemovalObservation {
            location_identity: location.location_identity,
            adapter_identity: String::from("unbound"),
            outcome: failure_outcome(failure),
            record_identity: None,
        },
    };
    if observed.location_identity != location.location_identity {
        return Err(super::Failure::ObservationMismatch);
    }
    debug_assert!(label.contains(':'));
    // An outcome that names no adapter is attributed to none, so it observes
    // nothing, whatever it reports.
    if observed.adapter_identity.is_empty() {
        return Ok(unobserved_effect(
            super::gate::Step {
                class: "location",
                label,
                action,
            },
            "unobserved",
        ));
    }
    let is_observed = matches!(observed.outcome, super::ports::DeletionOutcome::Succeeded);
    Ok(super::evidence::Effect {
        class: "location",
        subject: label,
        action,
        adapter_identity: Some(observed.adapter_identity),
        outcome: super::labels::outcome_label(observed.outcome),
        is_observed,
    })
}

fn unobserved_effect(step: super::gate::Step, outcome: &'static str) -> super::evidence::Effect {
    super::evidence::Effect {
        class: step.class,
        subject: step.label,
        action: step.action,
        adapter_identity: None,
        outcome,
        is_observed: false,
    }
}

fn record_derivatives(
    plan: &neural_stream_memory_ir_core::retention::PurgePlan,
    application: &mut super::flow::Application,
) {
    for derivative in &plan.derivatives {
        let label = format!(
            "derivative:{}",
            super::evidence::identity_hex(derivative.derivative_identity)
        );
        let disposition = super::labels::disposition_label(&derivative.disposition);
        let is_rebuilt = matches!(
            derivative.disposition,
            neural_stream_memory_ir_core::retention::DerivativeDisposition::Rebuilt { .. }
        );
        application.effects.push(super::evidence::Effect {
            class: "derivative",
            subject: label.clone(),
            action: disposition,
            adapter_identity: None,
            outcome: "recorded",
            is_observed: false,
        });
        if !is_rebuilt {
            application
                .unresolved
                .push(format!("{label}:{disposition}"));
        }
    }
}

/// Record each dependent the purge ran past on a recorded policy approval. It
/// stays unresolved, and the receipt names the approval.
fn record_approved_dependents(
    plan: &neural_stream_memory_ir_core::retention::PurgePlan,
    application: &mut super::flow::Application,
) {
    for dependent in &plan.approved_dependents {
        let label = format!("dependent:{}", dependent.artifact_id.as_str());
        application.effects.push(super::evidence::Effect {
            class: "dependent",
            subject: label.clone(),
            action: "approved-unresolved",
            adapter_identity: None,
            outcome: "recorded",
            is_observed: false,
        });
        application.unresolved.push(format!(
            "{label}:approved-unresolved:{}",
            super::evidence::identity_hex(dependent.approval)
        ));
    }
}

/// Map one bounded port failure to a non-successful observed outcome.
const fn failure_outcome(
    failure: crate::materialization::PortFailure,
) -> super::ports::DeletionOutcome {
    if matches!(failure, crate::materialization::PortFailure::Timeout) {
        return super::ports::DeletionOutcome::Uncertain;
    }
    if matches!(failure, crate::materialization::PortFailure::Cancelled) {
        return super::ports::DeletionOutcome::Uncertain;
    }
    if matches!(
        failure,
        crate::materialization::PortFailure::AuthorityRevoked
    ) {
        return super::ports::DeletionOutcome::Failed;
    }
    super::ports::DeletionOutcome::Unavailable
}

#[cfg(test)]
mod tests {
    #[test]
    // Pin an independently complete, successful whole purge with no inventory warning.
    fn complete_purge_has_no_inventory_warning() -> Result<(), crate::retention::Failure> {
        let facts = crate::retention::test_support::facts();
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(application.unresolved, Vec::<String>::new());
        assert_eq!(
            application.effects.capacity(),
            plan.locations.len() + plan.derivatives.len()
        );
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_payload_deleted
            ),
            (true, true)
        );
        Ok(())
    }

    #[test]
    // Pin that an unobserved location is not duplicated as an inventory-completeness warning.
    fn unobserved_location_does_not_add_a_second_inventory_warning()
    -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.locations[0].observed = false;
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(application.unobserved.len(), 1);
        assert_eq!(application.unobserved.capacity(), plan.locations.len());
        assert_eq!(application.unresolved, Vec::<String>::new());
        Ok(())
    }

    #[test]
    // Pin that cache eviction is not called an incomplete whole-payload inventory.
    fn cache_eviction_does_not_add_a_whole_inventory_warning()
    -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
        facts.inventory_complete = false;
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(application.unresolved, Vec::<String>::new());
        assert_eq!((application.is_cache_evicted,), (false,));
        Ok(())
    }

    #[test]
    // Pin that incomplete enumeration cannot become a complete payload deletion.
    fn incomplete_inventory_never_claims_deletion_complete() -> Result<(), crate::retention::Failure>
    {
        let mut facts = crate::retention::test_support::facts();
        facts.inventory_complete = false;
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_payload_deleted
            ),
            (false, false)
        );
        assert_eq!(
            application.status,
            super::super::evidence::Status::DeletionIncomplete
        );
        Ok(())
    }

    #[test]
    // Pin that an empty cache-only plan cannot become vacuous evidence of eviction.
    fn empty_eviction_plan_is_not_complete() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
        facts.locations.retain(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
        });
        let plan = crate::retention::test_support::purge_plan(&facts);
        assert_eq!((plan.locations.is_empty(),), (true,));
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_cache_evicted
            ),
            (false, false)
        );
        assert_eq!(
            application.status,
            super::super::evidence::Status::DeletionIncomplete
        );
        Ok(())
    }

    #[test]
    // Pin that a cache eviction reports cache-evicted only once every enumerated cache copy
    // reported an observed removal from a complete inventory: a failed, uncertain, timed-out,
    // unenumerated or incompletely inventoried eviction is incomplete.
    fn incomplete_eviction_is_not_cache_evicted() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts.clone());
        let mut host = crate::retention::test_support::Host::default();
        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            (
                application.status,
                application.decision,
                application.is_cache_evicted
            ),
            (super::super::evidence::Status::CacheEvicted, "evict", true)
        );

        let hosts = [
            (
                "failed",
                crate::retention::test_support::Host {
                    removal_outcome: super::super::ports::DeletionOutcome::Failed,
                    ..Default::default()
                },
            ),
            (
                "uncertain",
                crate::retention::test_support::Host {
                    removal_outcome: super::super::ports::DeletionOutcome::Uncertain,
                    ..Default::default()
                },
            ),
            (
                "timeout",
                crate::retention::test_support::Host {
                    removal_failure: Some(crate::materialization::PortFailure::Timeout),
                    ..Default::default()
                },
            ),
        ];
        for (name, mut host) in hosts {
            let application = super::remove(&mut host, &request, &plan)?;
            assert_eq!(
                (
                    application.status,
                    application.decision,
                    application.is_cache_evicted,
                    application.is_deletion_complete
                ),
                (
                    super::super::evidence::Status::DeletionIncomplete,
                    "evict",
                    false,
                    false
                ),
                "{name}"
            );
        }

        let mut unenumerated = facts.clone();
        for location in &mut unenumerated.locations {
            if location.class == neural_stream_memory_ir_core::retention::LocationClass::Cache {
                location.observed = false;
            }
        }
        let mut partial = facts;
        partial.inventory_complete = false;
        for (name, facts) in [("unenumerated", unenumerated), ("partial", partial)] {
            let plan = crate::retention::test_support::purge_plan(&facts);
            let request = crate::retention::test_support::request(facts);
            let mut host = crate::retention::test_support::Host::default();
            let application = super::remove(&mut host, &request, &plan)?;
            assert_eq!(
                (
                    application.status,
                    application.is_cache_evicted,
                    application.is_deletion_complete
                ),
                (
                    super::super::evidence::Status::DeletionIncomplete,
                    false,
                    false
                ),
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    // Pin that a whole purge or a cache eviction admitted by a hold release carries exactly the
    // released hold, as an observed withdrawal does, and that one with no release names none.
    fn purge_and_eviction_carry_exactly_the_released_hold() -> Result<(), crate::retention::Failure>
    {
        let (hold, release) = super::super::fixture::test_support::releasable_hold();
        for (scope, status) in [
            (
                neural_stream_memory_ir_core::retention::Scope::Whole,
                super::super::evidence::Status::PayloadPurged,
            ),
            (
                neural_stream_memory_ir_core::retention::Scope::CacheOnly,
                super::super::evidence::Status::CacheEvicted,
            ),
        ] {
            let mut facts = crate::retention::test_support::facts();
            facts.scope = scope;
            let plan = crate::retention::test_support::purge_plan(&facts);
            let request = crate::retention::test_support::request(facts.clone());
            let mut host = crate::retention::test_support::Host::default();
            let application = super::remove(&mut host, &request, &plan)?;
            assert_eq!(
                application.released_holds,
                Vec::<neural_stream_memory_ir_contracts_core::ContentIdentity>::new(),
                "{scope:?}"
            );

            facts.holds = vec![hold.clone()];
            facts.release = Some(release);
            let plan = crate::retention::test_support::purge_plan(&facts);
            let request = crate::retention::test_support::request(facts);
            let mut host = crate::retention::test_support::Host::default();
            let application = super::remove(&mut host, &request, &plan)?;
            assert_eq!(
                application.released_holds,
                [crate::retention::test_support::identity(0x61)],
                "{scope:?}"
            );
            assert_eq!(application.status, status, "{scope:?}");
        }
        Ok(())
    }

    #[test]
    // Pin that a purge leaves the core's tombstone once every location reported an observed
    // purge, and none while a location failed.
    fn only_a_complete_purge_leaves_its_tombstone() -> Result<(), crate::retention::Failure> {
        let facts = crate::retention::test_support::facts();
        let tombstone = neural_stream_memory_ir_core::retention::Tombstone {
            artifact_id: facts.artifact_id.clone(),
            content_identity: crate::retention::test_support::identity(0x11),
            policy_identity: crate::retention::test_support::identity(0x41),
            authority_decision: Some(crate::retention::test_support::identity(0x51)),
            lineage_identity: Some(crate::retention::test_support::identity(0x31)),
        };
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();
        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::PayloadPurged
        );
        assert_eq!(application.tombstone, Some(tombstone));

        let mut host = crate::retention::test_support::Host {
            removal_outcome: super::super::ports::DeletionOutcome::Failed,
            ..Default::default()
        };
        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::DeletionIncomplete
        );
        assert_eq!(application.tombstone, None);
        Ok(())
    }

    #[test]
    // Pin that a failed per-location observation blocks the complete-deletion claim.
    fn failed_location_never_claims_deletion_complete() -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.locations.retain(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Primary
        });
        facts.policy.allows_unresolved_remediation = true;
        facts.derivatives = vec![super::super::fixture::test_support::disabled_derivative(
            0x82,
        )];
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            removal_outcome: super::super::ports::DeletionOutcome::Failed,
            ..Default::default()
        };

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            application.effects.capacity(),
            plan.locations.len() + plan.derivatives.len()
        );
        assert_eq!(application.unresolved.capacity(), plan.derivatives.len());
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_payload_deleted
            ),
            (false, false)
        );
        assert_eq!(application.unobserved.len(), 1);
        Ok(())
    }

    #[test]
    // Pin authority revocation as a failed removal, not an unbound adapter.
    fn authority_revocation_maps_to_failed_deletion() {
        assert_eq!(
            super::failure_outcome(crate::materialization::PortFailure::AuthorityRevoked),
            super::super::ports::DeletionOutcome::Failed
        );
    }

    /// Name each effect by adapter, outcome, and observation.
    fn observations(
        application: &super::super::flow::Application,
    ) -> Vec<(Option<&str>, &'static str, bool)> {
        application
            .effects
            .iter()
            .map(|effect| {
                (
                    effect.adapter_identity.as_deref(),
                    effect.outcome,
                    effect.is_observed,
                )
            })
            .collect()
    }

    /// Name each effect subject, in effect order.
    fn subjects(application: &super::super::flow::Application) -> Vec<String> {
        application
            .effects
            .iter()
            .map(|effect| effect.subject.clone())
            .collect()
    }

    #[test]
    // Pin that a removal observation naming no adapter observes nothing, whatever outcome it
    // reports: each location is recorded unobserved with no adapter, and neither a purge nor an
    // eviction counts it as removed. The same purge from a named adapter is complete.
    fn removal_naming_no_adapter_is_not_observed() -> Result<(), crate::retention::Failure> {
        let facts = crate::retention::test_support::facts();
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);

        let mut named = crate::retention::test_support::Host::default();
        let application = super::remove(&mut named, &request, &plan)?;
        assert_eq!(
            observations(&application),
            [(Some("test.removal"), "succeeded", true); 6]
        );
        assert_eq!(
            application.status,
            super::super::evidence::Status::PayloadPurged
        );

        for outcome in [
            super::super::ports::DeletionOutcome::Succeeded,
            super::super::ports::DeletionOutcome::Failed,
        ] {
            let mut host = crate::retention::test_support::Host {
                removal_adapter: "",
                removal_outcome: outcome,
                ..Default::default()
            };
            let application = super::remove(&mut host, &request, &plan)?;
            assert_eq!(host.removal_calls, 6, "{outcome:?}");
            assert_eq!(
                observations(&application),
                [(None, "unobserved", false); 6],
                "{outcome:?}"
            );
            assert_eq!(
                application.unobserved,
                subjects(&application),
                "{outcome:?}"
            );
            assert_eq!(
                (
                    application.is_deletion_complete,
                    application.is_payload_deleted
                ),
                (false, false),
                "{outcome:?}"
            );
            assert_eq!(
                application.status,
                super::super::evidence::Status::DeletionIncomplete,
                "{outcome:?}"
            );
        }

        let mut facts = crate::retention::test_support::facts();
        facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            removal_adapter: "",
            ..Default::default()
        };
        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(observations(&application), [(None, "unobserved", false)]);
        assert_eq!(application.unobserved, subjects(&application));
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_cache_evicted
            ),
            (false, false)
        );
        Ok(())
    }

    #[test]
    // Pin that a dependent the purge runs past on a recorded approval stays
    // unresolved, and that the receipt names the approval.
    fn approved_unresolved_dependent_stays_unresolved() -> Result<(), crate::retention::Failure> {
        let approval =
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0x83; 32]);
        let mut facts = crate::retention::test_support::facts();
        facts.policy.allows_unresolved_remediation = true;
        facts.dependents = vec![super::super::fixture::test_support::approved_dependent(
            approval,
        )?];
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::remove(&mut host, &request, &plan)?;
        assert_eq!(
            application.unresolved,
            [format!(
                "dependent:artifact:image:task:approved-unresolved:{}",
                super::super::evidence::identity_hex(approval)
            )]
        );
        assert_eq!(
            application.effects.last(),
            Some(&super::super::evidence::Effect {
                class: "dependent",
                subject: "dependent:artifact:image:task".to_string(),
                action: "approved-unresolved",
                adapter_identity: None,
                outcome: "recorded",
                is_observed: false,
            })
        );
        assert_eq!(
            application.effects.capacity(),
            plan.locations.len() + plan.approved_dependents.len()
        );
        assert_eq!(
            (
                application.is_deletion_complete,
                application.is_payload_deleted
            ),
            (true, true)
        );
        Ok(())
    }
}

#[cfg(test)]
mod unpinned_guard_tests {
    //! Guards the mutation sweep found unpinned: a removal observation naming
    //! another location, and the port-failure to outcome mapping.

    use super::*;

    // A removal reported at another location is refused, not recorded as the
    // requested one's removal.
    #[test]
    fn a_removal_at_another_location_is_refused() -> Result<(), crate::retention::Failure> {
        let facts = crate::retention::test_support::facts();
        let plan = crate::retention::test_support::purge_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host {
            observed_location: Some(crate::retention::test_support::identity(0xEE)),
            ..Default::default()
        };
        let refusal = super::remove(&mut host, &request, &plan)
            .err()
            .expect("a removal at another location is refused");
        assert!(
            matches!(refusal, crate::retention::Failure::ObservationMismatch),
            "{refusal:?}"
        );
        Ok(())
    }

    // A timed-out or cancelled removal may have happened, so it is uncertain
    // rather than failed, and an authority revocation is a failure.
    #[test]
    fn a_bounded_port_failure_maps_to_its_outcome() {
        let outcome = |failure| failure_outcome(failure);
        assert_eq!(
            (
                outcome(crate::materialization::PortFailure::Timeout),
                outcome(crate::materialization::PortFailure::Cancelled),
                outcome(crate::materialization::PortFailure::AuthorityRevoked),
                outcome(crate::materialization::PortFailure::Unavailable),
                outcome(crate::materialization::PortFailure::MissingCapability),
            ),
            (
                super::super::ports::DeletionOutcome::Uncertain,
                super::super::ports::DeletionOutcome::Uncertain,
                super::super::ports::DeletionOutcome::Failed,
                super::super::ports::DeletionOutcome::Unavailable,
                super::super::ports::DeletionOutcome::Unavailable,
            )
        );
    }
}
