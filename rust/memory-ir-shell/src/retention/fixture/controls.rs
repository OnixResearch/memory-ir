//! Direct retention, hold, and policy controls.

/// An unexpired artifact stays retained with no planned effect.
pub(super) fn retained_unexpired() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.current_time = Some(0);
    super::run::evaluate_case(super::run::CaseInput {
        id: "retained-unexpired",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("retain:retained", 0, super::run::Deletion::Kept),
    })
}

/// A sensitive artifact without a declared purpose is refused under policy.
pub(super) fn missing_purpose() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.purpose = None;
    super::run::evaluate_case(super::run::CaseInput {
        id: "missing-purpose",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_denied("missing-purpose"),
    })
}

/// An expiring artifact with no current-time fact is refused, not clocked.
pub(super) fn missing_clock() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.current_time = None;
    super::run::evaluate_case(super::run::CaseInput {
        id: "missing-clock",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_denied("missing-clock"),
    })
}

/// A cache-only scope evicts retrieval copies and deletes no payload.
pub(super) fn cache_eviction() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.scope = neural_stream_memory_ir_core::retention::Scope::CacheOnly;
    super::run::evaluate_case(super::run::CaseInput {
        id: "cache-eviction-only",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("evict:cache-evicted", 1, super::run::Deletion::Evicted),
    })
}

/// An active hold blocks expiry-based purge and plans no effect.
pub(super) fn hold_blocks_expiry() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.holds = vec![super::sample::hold()];
    super::run::evaluate_case(super::run::CaseInput {
        id: "hold-blocks-expiry",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("retain:retained", 0, super::run::Deletion::Kept),
    })
}

/// Releasing a hold without current release authority is refused.
pub(super) fn hold_release_denied() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.holds = vec![super::sample::hold()];
    facts.release = Some(super::sample::release(super::sample::Grant::None));
    hold_release_denied_on(facts)
}

/// Run the hold-release-denied drill on these facts: refused
/// "authority-denied", while granting only the release completes the purge.
pub(super) fn hold_release_denied_on(
    facts: neural_stream_memory_ir_core::retention::Request,
) -> Result<super::model::CaseRow, crate::retention::Failure> {
    super::run::evaluate_case(super::run::CaseInput {
        id: "hold-release-denied",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_denied("authority-denied").controlled_by(grant_release),
    })
}

/// Grant only the requested hold release.
fn grant_release(facts: &mut neural_stream_memory_ir_core::retention::Request) {
    if let Some(release) = facts.release.as_mut() {
        release.authority.can_release_hold = true;
    }
}

/// A detected secret requires a bounded projection and no deletion.
pub(super) fn redaction_required() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.sensitivity = neural_stream_memory_ir_core::retention::SensitivityClass::SecretDetected {
        detector: super::sample::identity(0x71),
    };
    facts.policy.requires_redaction = true;
    super::run::evaluate_case(super::run::CaseInput {
        id: "redaction-required",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_pending("redact:redaction-required"),
    })
}

/// Expiry withdraws active use while payload bytes remain available.
pub(super) fn withdrawal() -> Result<super::model::CaseRow, crate::retention::Failure> {
    let mut facts = super::sample::request()?;
    facts.policy.withdraw_on_expiry = true;
    super::run::evaluate_case(super::run::CaseInput {
        id: "withdraw-on-expiry",
        facts,
        removal: super::adapter::Removal::Succeeded,
        target: None,
        expected: super::run::expect_clean("withdraw:withdrawn", 0, super::run::Deletion::Kept),
    })
}

#[cfg(test)]
mod withdrawal_tests {
    #[test]
    fn refused_and_unknown_source_transitions_never_claim_active_state()
    -> Result<(), crate::retention::Failure> {
        for (behaviour, outcome) in [
            (super::super::adapter::Withdrawal::Failed, "unobserved"),
            (super::super::adapter::Withdrawal::Unknown, "uncertain"),
        ] {
            let mut facts = super::super::sample::request()?;
            facts.policy.withdraw_on_expiry = true;
            let mut host = super::super::adapter::Harness::new(
                super::super::adapter::Removal::Succeeded,
                None,
            )
            .with_source(&facts)
            .with_withdrawal(behaviour);
            let result = crate::retention::execute(
                &mut host,
                super::super::sample::application(facts, 0x77),
            )?;
            let crate::retention::Outcome::Observed(receipt) = result else {
                return Err(crate::retention::Failure::Fixture);
            };
            assert_eq!(receipt.status, crate::retention::Status::WithdrawalRequired);
            assert_eq!(receipt.effects[0].outcome, outcome);
            assert!(!receipt.effects[0].is_observed);
            assert_eq!(host.withdrawal_calls(), 1);
            assert_eq!(
                host.source_status(),
                Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Active)
            );
            assert_eq!(
                receipt.unresolved,
                ["source-eligibility-transition-unobserved"]
            );
        }
        Ok(())
    }

    #[test]
    fn missing_current_authority_requires_an_effect_before_any_claim()
    -> Result<(), crate::retention::Failure> {
        let mut facts = super::super::sample::request()?;
        facts.policy.withdraw_on_expiry = true;
        facts.authority = None;
        let mut host =
            super::super::adapter::Harness::new(super::super::adapter::Removal::Succeeded, None)
                .with_source(&facts);
        let result =
            crate::retention::execute(&mut host, super::super::sample::application(facts, 0x78))?;
        let crate::retention::Outcome::Observed(receipt) = result else {
            return Err(crate::retention::Failure::Fixture);
        };
        assert_eq!(receipt.status, crate::retention::Status::WithdrawalRequired);
        assert_eq!(host.withdrawal_calls(), 0);
        assert!(!receipt.effects[0].is_observed);
        assert_eq!(receipt.effects[0].outcome, "required");
        Ok(())
    }
}
