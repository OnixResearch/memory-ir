//! Retries never repeat a retention effect or lose its record.
//!
//! A receipt write that fails after the effects carries the built receipt
//! back to be recorded, and a fence or disable whose port call fails is
//! recorded as an unobserved step. The host below keeps the state those
//! effects leave behind: a removed copy cannot be located again, the source
//! status really changes, and receipts are kept by retry identity. Its next
//! receipt write, and one chosen fence or disable call, can fail once.

use crate::materialization::PortFailure;
use neural_stream_memory_ir_contracts_core::{ArtifactStatus, ContentIdentity};

/// Stateful retention host whose next receipt write can fail once.
struct Host {
    removed: std::collections::BTreeSet<[u8; 32]>,
    source_status: ArtifactStatus,
    fail_next_record: bool,
    /// One-based fence call that fails once, when one is injected.
    fail_fence_call: Option<usize>,
    /// One-based disable call that fails once, when one is injected.
    fail_disable_call: Option<usize>,
    removal_calls: usize,
    withdrawal_calls: usize,
    fence_calls: usize,
    disable_calls: usize,
    receipts: Vec<super::Receipt>,
}

impl Host {
    /// A host whose source has `source_status` and whose next receipt write
    /// fails when `fail_next_record` is set.
    fn new(source_status: ArtifactStatus, fail_next_record: bool) -> Self {
        Self {
            removed: std::collections::BTreeSet::new(),
            source_status,
            fail_next_record,
            fail_fence_call: None,
            fail_disable_call: None,
            removal_calls: 0,
            withdrawal_calls: 0,
            fence_calls: 0,
            disable_calls: 0,
            receipts: Vec::new(),
        }
    }
}

const fn id(value: u8) -> ContentIdentity {
    ContentIdentity::from_digest([value; 32])
}

impl super::RemovalPort for Host {
    fn remove_location(
        &mut self,
        request: &super::DeletionRequest,
    ) -> Result<super::RemovalObservation, PortFailure> {
        self.removal_calls += 1;
        // A copy that is already gone cannot be located again, as the
        // private vault adapter reports for a vanished copy.
        if !self
            .removed
            .insert(request.location_identity.digest_bytes())
        {
            return Err(PortFailure::Unavailable);
        }
        Ok(super::RemovalObservation {
            location_identity: request.location_identity,
            adapter_identity: String::from("test.removal"),
            outcome: super::DeletionOutcome::Succeeded,
            record_identity: Some(id(0xa3)),
        })
    }
}

impl super::WithdrawalPort for Host {
    fn withdraw_eligibility(
        &mut self,
        request: &super::WithdrawalRequest,
    ) -> Result<super::WithdrawalObservation, PortFailure> {
        self.withdrawal_calls += 1;
        let previous_status = self.source_status;
        let is_observed = previous_status == request.previous_status
            && request.next_status == ArtifactStatus::Retracted;
        if is_observed {
            self.source_status = request.next_status;
        }
        Ok(super::WithdrawalObservation {
            artifact_id: request.artifact_id.clone(),
            content_identity: request.content_identity,
            previous_status,
            current_status: self.source_status,
            policy_identity: request.policy_identity,
            authority_decision: request.authority.decision_identity,
            adapter_identity: String::from("test.withdrawal"),
            record_identity: is_observed.then_some(id(0xa4)),
            is_observed,
        })
    }
}

impl super::RouteFencePort for Host {
    fn fence_routes(
        &mut self,
        subject: &super::Subject,
    ) -> Result<super::FenceObservation, PortFailure> {
        self.fence_calls += 1;
        if self.fail_fence_call == Some(self.fence_calls) {
            self.fail_fence_call = None;
            return Err(PortFailure::Unavailable);
        }
        Ok(super::FenceObservation {
            label: subject.label.clone(),
            fence_identity: id(0xa1),
            adapter_identity: String::from("test.fence"),
            is_fenced: true,
        })
    }
}

impl super::DisablePort for Host {
    fn disable_subject(
        &mut self,
        subject: &super::Subject,
    ) -> Result<super::DisableObservation, PortFailure> {
        self.disable_calls += 1;
        if self.fail_disable_call == Some(self.disable_calls) {
            self.fail_disable_call = None;
            return Err(PortFailure::Unavailable);
        }
        Ok(super::DisableObservation {
            label: subject.label.clone(),
            disable_identity: id(0xa2),
            adapter_identity: String::from("test.disable"),
            is_disabled: true,
            in_flight: 0,
        })
    }
}

impl super::ReceiptPort for Host {
    fn prior_receipt(
        &mut self,
        idempotency: ContentIdentity,
    ) -> Result<Option<super::Receipt>, PortFailure> {
        let expected = super::evidence::identity_hex(idempotency);
        Ok(self
            .receipts
            .iter()
            .find(|receipt| receipt.idempotency_blake3 == expected)
            .cloned())
    }

    fn record_receipt(&mut self, receipt: &super::Receipt) -> Result<(), PortFailure> {
        if self.fail_next_record {
            self.fail_next_record = false;
            return Err(PortFailure::Unavailable);
        }
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

/// Run one request whose receipt write fails, record the carried receipt,
/// then run the same request again, and return the carried receipt with the
/// outcomes of recording it and of the retry.
fn fail_record_then_retry(
    host: &mut Host,
    facts: &neural_stream_memory_ir_core::retention::Request,
) -> (super::Receipt, super::Outcome, super::Outcome) {
    let result = super::execute(host, super::test_support::request(facts.clone()));
    let Err(super::Failure::Unrecorded(unrecorded)) = result else {
        panic!("a failed receipt write must carry the receipt back, got {result:?}");
    };
    let receipt = unrecorded.receipt().clone();
    let recorded =
        super::record_unrecorded(host, unrecorded).expect("the carried receipt must be recorded");
    let retry = super::execute(host, super::test_support::request(facts.clone()))
        .expect("an exact retry of a recorded request must replay");
    (receipt, recorded, retry)
}

#[test]
// Pin that without a receipt failure a purge records once and an exact retry replays it.
fn recorded_purge_replays_without_another_removal() {
    let facts = super::test_support::facts();
    let mut host = Host::new(facts.status, false);

    let first = super::execute(&mut host, super::test_support::request(facts.clone()))
        .expect("the fixture purge must be recorded");
    let retry = super::execute(&mut host, super::test_support::request(facts))
        .expect("an exact retry must replay");

    let super::Outcome::Observed(receipt) = first else {
        panic!("a first run must be observed");
    };
    assert_eq!(receipt.status, super::Status::PayloadPurged);
    assert_eq!(retry, super::Outcome::Replay(receipt));
    assert_eq!((host.removal_calls, host.receipts.len()), (6, 1));
}

#[test]
// Pin that a purge whose receipt write fails is recorded from the carried receipt. Its copies
// are gone, so running it again would find none and record the deletion incomplete.
fn purge_receipt_failure_records_the_carried_receipt_without_removing_again() {
    let facts = super::test_support::facts();
    let mut host = Host::new(facts.status, true);

    let (receipt, recorded, retry) = fail_record_then_retry(&mut host, &facts);

    assert_eq!(
        (
            receipt.status,
            receipt.deletion_complete,
            receipt.payload_deleted
        ),
        (super::Status::PayloadPurged, true, true)
    );
    assert_eq!(
        recorded,
        super::Outcome::Observed(Box::new(receipt.clone()))
    );
    assert_eq!(retry, super::Outcome::Replay(Box::new(receipt.clone())));
    assert_eq!(host.removal_calls, 6);
    assert_eq!(host.receipts, [receipt]);
}

#[test]
// Pin that a withdrawal whose receipt write fails is recorded from the carried receipt. The
// source is already retracted, so running it again would be refused as a mismatch.
fn withdrawal_receipt_failure_records_the_carried_receipt_without_withdrawing_again() {
    let mut facts = super::test_support::facts();
    facts.policy.withdraw_on_expiry = true;
    let mut host = Host::new(facts.status, true);

    let (receipt, recorded, retry) = fail_record_then_retry(&mut host, &facts);

    assert_eq!(host.source_status, ArtifactStatus::Retracted);
    assert_eq!(receipt.status, super::Status::Withdrawn);
    assert_eq!(
        recorded,
        super::Outcome::Observed(Box::new(receipt.clone()))
    );
    assert_eq!(retry, super::Outcome::Replay(Box::new(receipt.clone())));
    assert_eq!(host.withdrawal_calls, 1);
    assert_eq!(host.receipts, [receipt]);
}

/// Fixture facts whose purge needs a derivative and a dependent fenced and disabled first.
fn remediation_facts() -> neural_stream_memory_ir_core::retention::Request {
    let mut facts = super::test_support::facts();
    facts.derivatives = vec![super::fixture::test_support::active_derivative(0x81)];
    facts.dependents =
        vec![super::fixture::test_support::pending_dependent().expect("pending dependent fixture")];
    facts
}

#[test]
// Pin that a remediation whose receipt write fails is recorded from the carried receipt, with
// each subject fenced and disabled once.
fn remediation_receipt_failure_records_the_carried_receipt_without_fencing_again() {
    let facts = remediation_facts();
    let mut host = Host::new(facts.status, true);

    let (receipt, recorded, retry) = fail_record_then_retry(&mut host, &facts);

    assert_eq!(receipt.status, super::Status::PurgeBlocked);
    assert_eq!(
        recorded,
        super::Outcome::Observed(Box::new(receipt.clone()))
    );
    assert_eq!(retry, super::Outcome::Replay(Box::new(receipt.clone())));
    assert_eq!((host.fence_calls, host.disable_calls), (2, 2));
    assert_eq!(host.receipts, [receipt]);
}

#[test]
// Pin that a fence or disable port call failing after an earlier step took effect is recorded
// as an unobserved step, so an exact retry replays the receipt instead of fencing and disabling
// again.
fn remediation_port_failure_is_recorded_unobserved_and_replayed() {
    let derivative = format!("derivative:{}", super::evidence::identity_hex(id(0x81)));
    let dependent = "dependent:artifact:image:task";
    for (fence_call, disable_call, unobserved, calls) in [
        (None, Some(1), format!("{derivative}:disable"), (2, 2)),
        (Some(2), None, format!("{dependent}:fence"), (2, 1)),
    ] {
        let facts = remediation_facts();
        let mut host = Host::new(facts.status, false);
        host.fail_fence_call = fence_call;
        host.fail_disable_call = disable_call;

        let first = super::execute(&mut host, super::test_support::request(facts.clone()))
            .expect("a failed remediation step must be recorded");
        let retry = super::execute(&mut host, super::test_support::request(facts))
            .expect("an exact retry must replay");

        let super::Outcome::Observed(receipt) = first else {
            panic!("a first run must be observed");
        };
        assert_eq!(receipt.status, super::Status::PurgeBlocked, "{unobserved}");
        assert_eq!(
            receipt.unobserved,
            std::slice::from_ref(&unobserved),
            "{unobserved}"
        );
        assert_eq!(retry, super::Outcome::Replay(receipt), "{unobserved}");
        assert_eq!(
            (host.fence_calls, host.disable_calls, host.receipts.len()),
            (calls.0, calls.1, 1),
            "{unobserved}"
        );
    }
}
