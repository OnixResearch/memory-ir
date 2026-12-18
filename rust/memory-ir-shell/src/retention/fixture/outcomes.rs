//! Location accounting, authority, and derivative remediation outcomes.

/// A fully observed purge deletes every enumerated payload copy.
pub(super) fn payload_purge() -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "payload-purge",
        facts: super::sample::request()?,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("purge:payload-purged", 6, super::run::Deletion::Purged)
            .leaving(super::sample::tombstone(Some(0x31))),
    })
}

/// A hold released by current authority leaves the artifact purgeable.
pub(super) fn hold_release_authorized() -> Result<super::model::CaseRow, crate::retention::Failure>
{
    let mut facts = super::sample::request()?;
    facts.holds = vec![super::sample::hold()];
    facts.release = Some(super::sample::release(super::sample::Grant::Release));
    super::run::evaluate_case(super::run::CaseInput {
        id: "hold-release-authorized",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("purge:payload-purged", 6, super::run::Deletion::Purged)
            .leaving(super::sample::tombstone(Some(0x31))),
    })
}

/// A purge without current purge authority is refused with no effect.
pub(super) fn unauthorized_purge() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.authority = Some(super::sample::authority(super::sample::Grant::Release));
    unauthorized_purge_on(facts)
}

/// Run the unauthorized-purge drill on these facts: refused
/// "authority-denied", while granting only purge authority completes the purge.
pub(super) fn unauthorized_purge_on(
    facts: neural_stream_memory_ir_core::retention::Request,
) -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "unauthorized-purge",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_denied("authority-denied").controlled_by(grant_purge),
    })
}

/// Grant only payload purge to the request's current authority.
fn grant_purge(facts: &mut neural_stream_memory_ir_core::retention::Request) {
    if let Some(authority) = facts.authority.as_mut() {
        authority.can_purge = true;
    }
}

/// A bound backup with no observed outcome blocks a complete-deletion claim.
pub(super) fn unobserved_backup() -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "unobserved-backup",
        facts: super::sample::request()?,
        removal: super::adapter::Removal::Unbound,
        target: Some(super::sample::identity(0x24)),
        expected: super::run::expect_clean(
            "purge:deletion-incomplete",
            6,
            super::run::Deletion::Incomplete,
        ),
    })
}

/// An uncertain deletion outcome never becomes a successful deletion.
pub(super) fn uncertain_deletion() -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "uncertain-deletion",
        facts: super::sample::request()?,
        removal: super::adapter::Removal::Uncertain,
        target: Some(super::sample::identity(0x23)),
        expected: super::run::expect_clean(
            "purge:deletion-incomplete",
            6,
            super::run::Deletion::Incomplete,
        ),
    })
}

/// A failed deletion adapter reports an incomplete deletion, not a success.
pub(super) fn failed_deletion() -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "failed-deletion",
        facts: super::sample::request()?,
        removal: super::adapter::Removal::Failed,
        target: Some(super::sample::identity(0x25)),
        expected: super::run::expect_clean(
            "purge:deletion-incomplete",
            6,
            super::run::Deletion::Incomplete,
        ),
    })
}

/// A timed-out deletion port leaves the outcome unknown, never successful.
pub(super) fn port_timeout() -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "port-timeout",
        facts: super::sample::request()?,
        removal: super::adapter::Removal::Timeout,
        target: Some(super::sample::identity(0x26)),
        expected: super::run::expect_clean(
            "purge:deletion-incomplete",
            6,
            super::run::Deletion::Incomplete,
        ),
    })
}

/// An unenumerated location blocks a complete-deletion claim and is named.
pub(super) fn missing_location_inventory()
-> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    for location in &mut facts.locations {
        if location.class == neural_stream_memory_ir_core::retention::LocationClass::Queue {
            location.observed = false;
        }
    }
    super::run::evaluate_case(super::run::CaseInput {
        id: "missing-location-inventory",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean(
            "purge:deletion-incomplete",
            5,
            super::run::Deletion::Incomplete,
        ),
    })
}

/// An active dependent adapter blocks purge until routes are disabled.
pub(super) fn dependent_blocks_purge() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.dependents = vec![super::sample::dependent(
        "artifact:image:task",
        neural_stream_memory_ir_core::retention::DependentState::Pending,
    )?];
    facts.derivatives = vec![super::sample::derivative(
        0x81,
        neural_stream_memory_ir_core::retention::DerivativeState::RoutingActive,
    )];
    super::run::evaluate_case(super::run::CaseInput {
        id: "dependent-blocks-purge",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_blocked("remediation-required:purge-blocked", (2, 2)),
    })
}

/// A disabled adapter leaves an unresolved derivative and no forgetting claim.
pub(super) fn routing_disabled_only() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.policy.allows_unresolved_remediation = true;
    facts.derivatives = vec![super::sample::derivative(
        0x81,
        neural_stream_memory_ir_core::retention::DerivativeState::RoutingDisabled,
    )];
    super::run::evaluate_case(super::run::CaseInput {
        id: "routing-disabled-only",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_unresolved_purge("purge:payload-purged", 6)
            .leaving(super::sample::tombstone(Some(0x31))),
    })
}

/// A completed purge whose request names no lineage root leaves a tombstone
/// that names none.
pub(super) fn tombstone_without_lineage() -> Result<super::model::CaseRow, crate::retention::Failure>
{
    let mut facts = super::sample::request()?;
    facts.lineage_identity = None;
    super::run::evaluate_case(super::run::CaseInput {
        id: "tombstone-without-lineage",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("purge:payload-purged", 6, super::run::Deletion::Purged)
            .leaving(super::sample::tombstone(None)),
    })
}

#[cfg(test)]
mod inventory_tests {
    fn observe(
        facts: neural_stream_memory_ir_core::retention::Request,
    ) -> Result<crate::retention::Receipt, crate::retention::Failure> {
        let mut host =
            super::super::adapter::Harness::new(super::super::adapter::Removal::Succeeded, None);
        let outcome =
            crate::retention::execute(&mut host, super::super::sample::application(facts, 0xb1))?;
        let crate::retention::Outcome::Observed(receipt) = outcome else {
            return Err(crate::retention::Failure::Fixture);
        };
        Ok(*receipt)
    }

    #[test]
    fn whole_scope_cache_only_never_claims_payload_purge() -> Result<(), crate::retention::Failure>
    {
        let mut facts = super::super::sample::request()?;
        facts.locations.retain(|location| {
            location.class == neural_stream_memory_ir_core::retention::LocationClass::Cache
        });
        let receipt = observe(facts)?;
        assert_eq!(receipt.status, crate::retention::Status::DeletionIncomplete);
        assert!(!receipt.payload_deleted);
        assert!(!receipt.deletion_complete);
        assert!(!receipt.cache_evicted);
        assert_eq!(receipt.unresolved, ["location-inventory-incomplete"]);
        Ok(())
    }

    #[test]
    fn every_summary_payload_manifest_and_cache_copy_needs_its_own_observed_location()
    -> Result<(), crate::retention::Failure> {
        let mut facts = super::super::sample::request()?;
        facts.required_copies.extend([
            super::super::sample::identity(0x81),
            super::super::sample::identity(0x82),
            super::super::sample::identity(0x83),
        ]);
        let missing = observe(facts.clone())?;
        assert_eq!(missing.status, crate::retention::Status::DeletionIncomplete);
        assert!(!missing.payload_deleted);
        for (location, content) in [(0xa1, 0x81), (0xa2, 0x82), (0xa3, 0x83)] {
            facts
                .locations
                .push(neural_stream_memory_ir_core::retention::LocationInventory {
                    class: neural_stream_memory_ir_core::retention::LocationClass::Primary,
                    location_identity: super::super::sample::identity(location),
                    content_identity: super::super::sample::identity(content),
                    observed: true,
                });
        }
        let observed = observe(facts.clone())?;
        assert_eq!(observed.status, crate::retention::Status::PayloadPurged);
        assert!(observed.payload_deleted);
        facts.locations[7].observed = false;
        let uncertain = observe(facts)?;
        assert_eq!(
            uncertain.status,
            crate::retention::Status::DeletionIncomplete
        );
        assert!(!uncertain.deletion_complete);
        assert!(!uncertain.unobserved.is_empty());
        Ok(())
    }

    #[test]
    fn derivative_plan_is_not_an_observed_route_fence_or_disablement()
    -> Result<(), crate::retention::Failure> {
        let mut facts = super::super::sample::request()?;
        facts.policy.allows_unresolved_remediation = true;
        facts.derivatives = vec![super::super::sample::derivative(
            0x81,
            neural_stream_memory_ir_core::retention::DerivativeState::RoutingDisabled,
        )];
        let receipt = observe(facts)?;
        assert_eq!(receipt.status, crate::retention::Status::PayloadPurged);
        assert!(receipt.payload_deleted);
        assert!(!receipt.route_fenced);
        assert!(!receipt.adapter_disabled);
        assert!(receipt.effects.iter().any(|effect| {
            effect.class == "derivative" && !effect.is_observed && effect.outcome == "recorded"
        }));
        Ok(())
    }
}
