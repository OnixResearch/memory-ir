//! Idempotent retry scenario and effect-call accounting.

/// Effect-port calls actually observed during one fixture interval.
#[derive(Clone, Copy)]
struct EffectCalls {
    fence_calls: u32,
    disable_calls: u32,
    withdrawal_calls: u32,
    removal_calls: u32,
}

impl EffectCalls {
    fn observe(harness: &super::super::adapter::Harness) -> Self {
        Self {
            fence_calls: harness.fence_calls(),
            disable_calls: harness.disable_calls(),
            withdrawal_calls: harness.withdrawal_calls(),
            removal_calls: harness.removal_calls(),
        }
    }

    fn since(self, previous: Self) -> Result<Self, crate::retention::Failure> {
        Ok(Self {
            fence_calls: self
                .fence_calls
                .checked_sub(previous.fence_calls)
                .ok_or(crate::retention::Failure::Fixture)?,
            disable_calls: self
                .disable_calls
                .checked_sub(previous.disable_calls)
                .ok_or(crate::retention::Failure::Fixture)?,
            withdrawal_calls: self
                .withdrawal_calls
                .checked_sub(previous.withdrawal_calls)
                .ok_or(crate::retention::Failure::Fixture)?,
            removal_calls: self
                .removal_calls
                .checked_sub(previous.removal_calls)
                .ok_or(crate::retention::Failure::Fixture)?,
        })
    }
}

/// Replay one identical retry and require that it plans no further effect.
pub(super) fn duplicate_retry() -> Result<super::super::model::CaseRow, crate::retention::Failure> {
    let mut harness =
        super::super::adapter::Harness::new(super::super::adapter::Removal::Succeeded, None);
    duplicate_retry_on(&mut harness)
}

fn duplicate_retry_on(
    harness: &mut super::super::adapter::Harness,
) -> Result<super::super::model::CaseRow, crate::retention::Failure> {
    duplicate_retry_with_identity(harness, super::super::sample::request()?, 0x91)
}

/// Run `facts` once, then again under the retry identity byte given.
fn duplicate_retry_with_identity(
    harness: &mut super::super::adapter::Harness,
    facts: neural_stream_memory_ir_core::retention::Request,
    replay_identity_byte: u8,
) -> Result<super::super::model::CaseRow, crate::retention::Failure> {
    let first = crate::retention::execute(
        harness,
        super::super::sample::application(facts.clone(), 0x91),
    )?;
    let first_blake3 = super::receipt_of(&first).receipt_blake3.clone();
    let before = EffectCalls::observe(harness);
    let replay = crate::retention::execute(
        harness,
        super::super::sample::application(facts, replay_identity_byte),
    )?;
    let receipt = super::receipt_of(&replay);
    let additional = EffectCalls::observe(harness).since(before)?;
    if !matches!(replay, crate::retention::Outcome::Replay(_)) || receipt.decision != "purge" {
        return Err(crate::retention::Failure::Fixture);
    }
    let is_passed = receipt.status == crate::retention::Status::PayloadPurged
        && receipt.deletion_complete
        && receipt.payload_deleted
        && receipt.tombstone == Some(super::super::sample::tombstone(Some(0x31)))
        && !receipt.unlearning_claimed
        && first_blake3 == receipt.receipt_blake3
        && additional.fence_calls == 0
        && additional.disable_calls == 0
        && additional.withdrawal_calls == 0
        && additional.removal_calls == 0;
    Ok(super::super::model::CaseRow {
        id: "duplicate-retry-idempotent",
        outcome: format!(
            "replay:{}",
            crate::retention::labels::status_label(receipt.status)
        ),
        denial: receipt.denial,
        fence_calls: additional.fence_calls,
        disable_calls: additional.disable_calls,
        removal_calls: additional.removal_calls,
        deletion_complete: receipt.deletion_complete,
        payload_deleted: receipt.payload_deleted,
        unobserved: receipt.unobserved.clone(),
        unresolved: receipt.unresolved.clone(),
        unlearning_claimed: receipt.unlearning_claimed,
        receipt_blake3: Some(first_blake3),
        passed: is_passed,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn retry_lookup_effects_are_observed_and_cannot_pass() -> Result<(), crate::retention::Failure>
    {
        for (effect, expected) in [
            (
                super::super::super::adapter::ReplayLookupEffect::Fence,
                (1, 0, 0, 0),
            ),
            (
                super::super::super::adapter::ReplayLookupEffect::Disable,
                (0, 1, 0, 0),
            ),
            (
                super::super::super::adapter::ReplayLookupEffect::Withdrawal,
                (0, 0, 1, 0),
            ),
            (
                super::super::super::adapter::ReplayLookupEffect::Removal,
                (0, 0, 0, 1),
            ),
        ] {
            let mut harness = super::super::super::adapter::Harness::new(
                super::super::super::adapter::Removal::Succeeded,
                None,
            )
            .with_replay_lookup_effect(effect);
            let row = super::duplicate_retry_on(&mut harness)?;
            assert_eq!(
                (
                    row.fence_calls,
                    row.disable_calls,
                    harness.withdrawal_calls(),
                    row.removal_calls
                ),
                expected,
                "{effect:?}"
            );
            assert!(!row.passed, "{effect:?}");
        }
        Ok(())
    }

    #[test]
    fn a_new_retry_identity_cannot_be_reported_as_replayed() {
        let mut harness = super::super::super::adapter::Harness::new(
            super::super::super::adapter::Removal::Succeeded,
            None,
        );
        assert!(matches!(
            super::duplicate_retry_with_identity(
                &mut harness,
                super::super::super::sample::request().expect("valid sample request"),
                0x92
            ),
            Err(crate::retention::Failure::Fixture)
        ));
    }

    #[test]
    // Pin that the replayed purge passes only on the campaign tombstone: the same replay of a
    // request that names no lineage root leaves a tombstone naming none, and fails.
    fn a_replay_leaving_another_tombstone_cannot_pass() -> Result<(), crate::retention::Failure> {
        let harness = || {
            super::super::super::adapter::Harness::new(
                super::super::super::adapter::Removal::Succeeded,
                None,
            )
        };
        let row = super::duplicate_retry_on(&mut harness())?;
        assert_eq!(
            (row.outcome.as_str(), row.passed),
            ("replay:payload-purged", true)
        );

        let mut facts = super::super::super::sample::request()?;
        facts.lineage_identity = None;
        let row = super::duplicate_retry_with_identity(&mut harness(), facts, 0x91)?;
        assert_eq!(
            (row.outcome.as_str(), row.passed),
            ("replay:payload-purged", false)
        );
        Ok(())
    }

    #[test]
    fn a_replayed_incomplete_deletion_cannot_be_reported_as_purged()
    -> Result<(), crate::retention::Failure> {
        let mut harness = super::super::super::adapter::Harness::new(
            super::super::super::adapter::Removal::Failed,
            None,
        );
        let row = super::duplicate_retry_on(&mut harness)?;
        assert_eq!(row.outcome, "replay:deletion-incomplete");
        assert!(!row.passed);
        assert!(!row.payload_deleted);
        Ok(())
    }
}
