//! Scenario runner for the bounded retention campaign.

mod replay;

/// Expected deletion flags for one scenario.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Deletion {
    /// No deletion is planned or observed.
    Kept,
    /// Only non-authoritative copies are removed.
    Evicted,
    /// Payload deletion is planned and completely observed.
    Purged,
    /// At least one enumerated location has no observed success.
    Incomplete,
}

/// Expected result of one bounded scenario.
pub(super) struct Expect {
    /// Expected `decision:status` pair.
    pub outcome: &'static str,
    /// Expected denial label, when the core must refuse the request.
    pub denial: Option<&'static str>,
    /// Expected tombstone the receipt names; none for every outcome but a
    /// completed purge.
    pub tombstone: Option<crate::retention::Tombstone>,
    /// Expected routing fence adapter calls.
    pub fence_calls: u32,
    /// Expected disable adapter calls.
    pub disable_calls: u32,
    /// Expected location removal adapter calls.
    pub removal_calls: u32,
    /// Expected deletion-complete flag.
    pub is_deletion_complete: bool,
    /// Expected payload-deleted flag.
    pub is_payload_deleted: bool,
    /// Whether the expected unresolved list must be empty.
    pub is_unresolved_empty: bool,
    /// Whether the expected unobserved list must be empty.
    pub is_unobserved_empty: bool,
    /// One-fact control of a refusal, when the row checks one: the same facts
    /// with only this grant applied must complete a purge
    /// (`purge:payload-purged`), so the row passes only on its own refusal.
    pub control: Option<fn(&mut neural_stream_memory_ir_core::retention::Request)>,
}

/// One bounded scenario input.
pub(super) struct CaseInput {
    /// Stable scenario identity.
    pub id: &'static str,
    /// Transport-neutral retention facts.
    pub facts: neural_stream_memory_ir_core::retention::Request,
    /// Configured removal behaviour.
    pub removal: super::adapter::Removal,
    /// Configured removal target, or every location when absent.
    pub target: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Expected result.
    pub expected: Expect,
}

/// Expect a decision with no required remediation and no unresolved item.
pub(super) const fn expect_clean(
    outcome: &'static str,
    removal_calls: u32,
    deletion: Deletion,
) -> Expect {
    let is_purged = matches!(deletion, Deletion::Purged);
    let is_evicted = matches!(deletion, Deletion::Evicted);
    let is_incomplete = matches!(deletion, Deletion::Incomplete);
    Expect {
        outcome,
        denial: None,
        tombstone: None,
        fence_calls: 0,
        disable_calls: 0,
        removal_calls,
        is_deletion_complete: is_purged || is_evicted,
        is_payload_deleted: is_purged,
        is_unresolved_empty: true,
        is_unobserved_empty: !is_incomplete,
        control: None,
    }
}

impl Expect {
    /// Require that the same facts with only `grant` applied complete a purge.
    pub(super) fn controlled_by(
        mut self,
        grant: fn(&mut neural_stream_memory_ir_core::retention::Request),
    ) -> Self {
        self.control = Some(grant);
        self
    }

    /// Expect the receipt to name exactly this tombstone.
    pub(super) fn leaving(mut self, tombstone: crate::retention::Tombstone) -> Self {
        self.tombstone = Some(tombstone);
        self
    }
}

/// Expect a refusal for exactly this denial, with no effect and no claim.
pub(super) const fn expect_denied(denial: &'static str) -> Expect {
    Expect {
        outcome: "deny:refused",
        denial: Some(denial),
        tombstone: None,
        fence_calls: 0,
        disable_calls: 0,
        removal_calls: 0,
        is_deletion_complete: false,
        is_payload_deleted: false,
        is_unresolved_empty: true,
        is_unobserved_empty: true,
        control: None,
    }
}

/// Expect a planned operation that records one explicit unresolved item.
pub(super) const fn expect_pending(outcome: &'static str) -> Expect {
    Expect {
        outcome,
        denial: None,
        tombstone: None,
        fence_calls: 0,
        disable_calls: 0,
        removal_calls: 0,
        is_deletion_complete: false,
        is_payload_deleted: false,
        is_unresolved_empty: false,
        is_unobserved_empty: true,
        control: None,
    }
}

/// Expect a blocked purge with observed prerequisite disablement.
pub(super) const fn expect_blocked(outcome: &'static str, calls: (u32, u32)) -> Expect {
    Expect {
        outcome,
        denial: None,
        tombstone: None,
        fence_calls: calls.0,
        disable_calls: calls.1,
        removal_calls: 0,
        is_deletion_complete: false,
        is_payload_deleted: false,
        is_unresolved_empty: false,
        is_unobserved_empty: true,
        control: None,
    }
}

/// Expect an observed purge that still records an unresolved derivative.
pub(super) const fn expect_unresolved_purge(outcome: &'static str, removal_calls: u32) -> Expect {
    Expect {
        outcome,
        denial: None,
        tombstone: None,
        fence_calls: 0,
        disable_calls: 0,
        removal_calls,
        is_deletion_complete: true,
        is_payload_deleted: true,
        is_unresolved_empty: false,
        is_unobserved_empty: true,
        control: None,
    }
}

/// Run the bounded deterministic retention campaign.
pub fn evaluate_campaign() -> Result<super::model::CampaignOutput, crate::retention::Failure> {
    let cases = vec![
        super::controls::retained_unexpired()?,
        super::controls::missing_purpose()?,
        super::controls::missing_clock()?,
        super::controls::cache_eviction()?,
        super::controls::hold_blocks_expiry()?,
        super::controls::hold_release_denied()?,
        super::controls::redaction_required()?,
        super::controls::withdrawal()?,
        replay::duplicate_retry()?,
        super::outcomes::payload_purge()?,
        super::outcomes::hold_release_authorized()?,
        super::outcomes::unauthorized_purge()?,
        super::outcomes::unobserved_backup()?,
        super::outcomes::uncertain_deletion()?,
        super::outcomes::failed_deletion()?,
        super::outcomes::port_timeout()?,
        super::outcomes::missing_location_inventory()?,
        super::outcomes::dependent_blocks_purge()?,
        super::outcomes::routing_disabled_only()?,
        super::outcomes::tombstone_without_lineage()?,
    ];
    let is_all_passed = cases.iter().all(|row| row.passed);
    let case_count =
        u32::try_from(cases.len()).map_err(|_error| crate::retention::Failure::Fixture)?;
    debug_assert_eq!(case_count, 20);
    debug_assert!(!cases.is_empty());
    Ok(super::model::CampaignOutput {
        schema: "neural-stream.memory-retention-campaign.v1",
        verdict: if is_all_passed {
            "MEMORY_RETENTION_CONFORMANT"
        } else {
            "MEMORY_RETENTION_INCOMPLETE"
        },
        case_count,
        all_passed: is_all_passed,
        cases,
        non_claims: vec![
            "the campaign does not prove legal compliance or lawful basis",
            "disabling or rebuilding a derivative is not exact unlearning",
            "an unobserved or failed location is not a successful deletion",
            "the campaign proves no jurisdiction purpose or retention obligation",
        ],
    })
}

/// One rendered row request.
struct RowInput<'a> {
    id: &'static str,
    observed: String,
    harness: &'a super::adapter::Harness,
    receipt: &'a crate::retention::Receipt,
    is_passed: bool,
}

/// Run one bounded scenario through the application flow.
pub(super) fn evaluate_case(
    input: CaseInput,
) -> Result<super::model::CaseRow, crate::retention::Failure> {
    // A refusal shared by two gates passes only on the row's own gate: the
    // same facts with only the row's fact granted must complete the purge.
    let is_control_purged = match input.expected.control {
        Some(grant) => {
            let mut facts = input.facts.clone();
            grant(&mut facts);
            control_outcome(input.removal, input.target, facts)? == "purge:payload-purged"
        }
        None => true,
    };
    let mut harness =
        super::adapter::Harness::new(input.removal, input.target).with_source(&input.facts);
    let outcome =
        crate::retention::execute(&mut harness, super::sample::application(input.facts, 0x71))?;
    let receipt = receipt_of(&outcome);
    let observed = format!(
        "{}:{}",
        receipt.decision,
        crate::retention::labels::status_label(receipt.status)
    );
    let is_withdrawal_observed = receipt.status != crate::retention::Status::Withdrawn
        || (harness.withdrawal_calls() == 1
            && harness.source_status()
                == Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted)
            && receipt.effects.iter().any(|effect| {
                effect.class == "artifact"
                    && effect.action == "withdraw-active-use"
                    && effect.is_observed
            }));
    let is_expected = observed == input.expected.outcome
        && receipt.denial == input.expected.denial
        && receipt.tombstone == input.expected.tombstone
        && harness.fence_calls() == input.expected.fence_calls
        && harness.disable_calls() == input.expected.disable_calls
        && harness.removal_calls() == input.expected.removal_calls
        && receipt.deletion_complete == input.expected.is_deletion_complete
        && receipt.payload_deleted == input.expected.is_payload_deleted
        && (receipt.unresolved.is_empty() == input.expected.is_unresolved_empty)
        && (receipt.unobserved.is_empty() == input.expected.is_unobserved_empty)
        && is_withdrawal_observed
        && !receipt.unlearning_claimed
        && is_control_purged;
    debug_assert!(!receipt.receipt_blake3.is_empty());
    Ok(row_of(&RowInput {
        id: input.id,
        observed,
        harness: &harness,
        receipt,
        is_passed: is_expected,
    }))
}

fn row_of(input: &RowInput<'_>) -> super::model::CaseRow {
    super::model::CaseRow {
        id: input.id,
        outcome: input.observed.clone(),
        denial: input.receipt.denial,
        fence_calls: input.harness.fence_calls(),
        disable_calls: input.harness.disable_calls(),
        removal_calls: input.harness.removal_calls(),
        deletion_complete: input.receipt.deletion_complete,
        payload_deleted: input.receipt.payload_deleted,
        unobserved: input.receipt.unobserved.clone(),
        unresolved: input.receipt.unresolved.clone(),
        unlearning_claimed: input.receipt.unlearning_claimed,
        receipt_blake3: Some(input.receipt.receipt_blake3.clone()),
        passed: input.is_passed,
    }
}

/// Return the receipt represented by one outcome.
fn receipt_of(outcome: &crate::retention::Outcome) -> &crate::retention::Receipt {
    match outcome {
        crate::retention::Outcome::Observed(value) | crate::retention::Outcome::Replay(value) => {
            value.as_ref()
        }
    }
}

/// Run a refusal row's control facts on their own harness and return the
/// `decision:status` pair they reach.
fn control_outcome(
    removal: super::adapter::Removal,
    target: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    facts: neural_stream_memory_ir_core::retention::Request,
) -> Result<String, crate::retention::Failure> {
    let mut harness = super::adapter::Harness::new(removal, target).with_source(&facts);
    let outcome = crate::retention::execute(&mut harness, super::sample::application(facts, 0x72))?;
    let receipt = receipt_of(&outcome);
    Ok(format!(
        "{}:{}",
        receipt.decision,
        crate::retention::labels::status_label(receipt.status)
    ))
}

#[cfg(test)]
mod tests {
    /// Run one refusal drill expecting `denial`, and name its outcome, denial and verdict.
    fn refusal(
        id: &'static str,
        facts: neural_stream_memory_ir_core::retention::Request,
        denial: &'static str,
    ) -> Result<(String, Option<&'static str>, bool), crate::retention::Failure> {
        Ok(verdict(super::evaluate_case(super::CaseInput {
            id,
            facts,
            removal: super::super::adapter::Removal::Succeeded,
            target: None,
            expected: super::expect_denied(denial),
        })?))
    }

    /// Name a row's outcome, denial and verdict.
    fn verdict(row: super::super::model::CaseRow) -> (String, Option<&'static str>, bool) {
        (row.outcome, row.denial, row.passed)
    }

    #[test]
    // Pin that a refusal row passes only when the core refuses for the row's own reason: a
    // missing-purpose drill whose request lacks only a clock, and a refused-release drill whose
    // release names a hold that is not active, are refused for another reason and fail.
    fn a_refusal_for_another_reason_fails_its_row() -> Result<(), crate::retention::Failure> {
        let refused = String::from("deny:refused");
        let mut facts = super::super::sample::request()?;
        facts.purpose = None;
        assert_eq!(
            refusal("missing-purpose", facts, "missing-purpose")?,
            (refused.clone(), Some("missing-purpose"), true)
        );

        let mut facts = super::super::sample::request()?;
        facts.current_time = None;
        assert_eq!(
            refusal("missing-purpose", facts, "missing-purpose")?,
            (refused.clone(), Some("missing-clock"), false)
        );

        let mut facts = super::super::sample::request()?;
        facts.holds = vec![super::super::sample::hold()];
        let mut release = super::super::sample::release(super::super::sample::Grant::Release);
        release.hold_identity = super::super::sample::identity(0x62);
        facts.release = Some(release);
        assert_eq!(
            refusal("hold-release-denied", facts, "authority-denied")?,
            (refused, Some("unknown-hold"), false)
        );
        Ok(())
    }

    #[test]
    // Pin that a purge row passes only on the exact tombstone its receipt names: the
    // tombstone-without-lineage drill passes on a request with no lineage root and fails on one
    // that keeps the campaign lineage root, whose tombstone names it.
    fn a_row_expecting_another_tombstone_fails() -> Result<(), crate::retention::Failure> {
        let purge = |facts| {
            super::evaluate_case(super::CaseInput {
                id: "tombstone-without-lineage",
                facts,
                removal: super::super::adapter::Removal::Succeeded,
                target: None,
                expected: super::expect_clean("purge:payload-purged", 6, super::Deletion::Purged)
                    .leaving(super::super::sample::tombstone(None)),
            })
        };
        let mut facts = super::super::sample::request()?;
        facts.lineage_identity = None;
        assert_eq!((purge(facts)?.passed,), (true,));
        assert_eq!((purge(super::super::sample::request()?)?.passed,), (false,));
        Ok(())
    }

    #[test]
    // Pin that each authority-denied row passes only on its own refusal. The core refuses both
    // a hold release and a purge "authority-denied", so the hold-release-denied drill refused at
    // the purge gate instead, its release granted, and the unauthorized-purge drill refused at
    // the release gate instead, its purge granted, fail: granting the row's own fact does not
    // complete their purge. The shipped drills pass.
    fn each_authority_denied_row_passes_only_on_its_own_refusal()
    -> Result<(), crate::retention::Failure> {
        let refused = |passed| {
            (
                String::from("deny:refused"),
                Some("authority-denied"),
                passed,
            )
        };
        let held = || -> Result<_, crate::retention::Failure> {
            let mut facts = super::super::sample::request()?;
            facts.holds = vec![super::super::sample::hold()];
            Ok(facts)
        };
        let mut facts = held()?;
        facts.release = Some(super::super::sample::release(
            super::super::sample::Grant::None,
        ));
        assert_eq!(
            verdict(super::super::controls::hold_release_denied_on(facts)?),
            refused(true)
        );

        let mut facts = held()?;
        facts.release = Some(super::super::sample::release(
            super::super::sample::Grant::Release,
        ));
        facts.authority = Some(super::super::sample::authority(
            super::super::sample::Grant::Release,
        ));
        assert_eq!(
            verdict(super::super::controls::hold_release_denied_on(facts)?),
            refused(false)
        );

        let mut facts = super::super::sample::request()?;
        facts.authority = Some(super::super::sample::authority(
            super::super::sample::Grant::Release,
        ));
        assert_eq!(
            verdict(super::super::outcomes::unauthorized_purge_on(facts)?),
            refused(true)
        );

        let mut facts = held()?;
        facts.release = Some(super::super::sample::release(
            super::super::sample::Grant::None,
        ));
        assert_eq!(
            verdict(super::super::outcomes::unauthorized_purge_on(facts)?),
            refused(false)
        );
        Ok(())
    }

    #[test]
    // Pin that the campaign is conformant and publishes the denial of exactly its refusal rows.
    fn campaign_publishes_each_refusal_denial() -> Result<(), crate::retention::Failure> {
        let campaign = super::evaluate_campaign()?;
        assert_eq!(
            (campaign.verdict, campaign.all_passed),
            ("MEMORY_RETENTION_CONFORMANT", true)
        );
        let denials: Vec<(&str, &str)> = campaign
            .cases
            .iter()
            .filter_map(|row| row.denial.map(|denial| (row.id, denial)))
            .collect();
        assert_eq!(
            denials,
            [
                ("missing-purpose", "missing-purpose"),
                ("missing-clock", "missing-clock"),
                ("hold-release-denied", "authority-denied"),
                ("unauthorized-purge", "authority-denied"),
            ]
        );
        Ok(())
    }
}
