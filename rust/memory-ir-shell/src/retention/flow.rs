//! Retention application operation and observed receipt assembly.
//!
//! The deterministic core decides. This shell fences dependent routes, disables
//! the affected subjects, removes payload copies through per-location adapters,
//! and records only observed outcomes. It grants no legal authority and makes
//! no unlearning claim.

use super::ports::{DisablePort, RemovalPort, RouteFencePort, WithdrawalPort};

/// Complete application request after inbound transport mapping.
pub struct Request {
    /// Retry-coalescing identity for this operation.
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content identity of the complete request as computed by the caller.
    pub request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Transport-neutral retention facts.
    pub facts: neural_stream_memory_ir_core::retention::Request,
    /// Exact inbound adapter identity retained in the receipt.
    pub adapter_identity: String,
}

/// Observed result of one retention operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Exact prior receipt returned without another adapter call.
    Replay(Box<super::evidence::Receipt>),
    /// New adapter observations recorded in this receipt.
    Observed(Box<super::evidence::Receipt>),
}

/// Built receipt of one operation that the receipt adapter failed to record.
///
/// The operation already ran, so every effect the receipt names happened.
/// [`record_unrecorded`] records the receipt without another adapter effect.
#[derive(Debug)]
pub struct Unrecorded {
    /// Retry-coalescing identity the receipt is recorded under.
    idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Built receipt of the operation.
    receipt: Box<super::evidence::Receipt>,
}

impl Unrecorded {
    /// Return the built receipt, which names every effect the operation
    /// performed.
    #[must_use]
    pub fn receipt(&self) -> &super::evidence::Receipt {
        &self.receipt
    }
}

/// Observed and planned facts assembled from one core decision.
pub(super) struct Application {
    pub status: super::evidence::Status,
    pub decision: &'static str,
    pub denial: Option<&'static str>,
    pub deletion_state: Option<&'static str>,
    pub tombstone: Option<neural_stream_memory_ir_core::retention::Tombstone>,
    pub effects: Vec<super::evidence::Effect>,
    pub unobserved: Vec<String>,
    pub unresolved: Vec<String>,
    pub is_deletion_complete: bool,
    pub is_payload_deleted: bool,
    pub is_cache_evicted: bool,
    pub is_route_fenced: bool,
    pub is_adapter_disabled: bool,
    pub released_holds: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Evaluate, execute, and record one retention request.
///
/// An exact retry of a recorded request returns the prior receipt with no
/// further adapter call. A reused retry identity with different facts fails
/// closed. When the receipt adapter fails after the effects ran, the receipt
/// comes back in [`super::Failure::Unrecorded`]; record it with
/// [`record_unrecorded`] rather than running the request again.
pub fn execute<Host>(host: &mut Host, request: Request) -> Result<Outcome, super::Failure>
where
    Host: RouteFencePort + DisablePort + RemovalPort + WithdrawalPort + super::ports::ReceiptPort,
{
    if let Some(outcome) = prior_outcome(host, &request)? {
        return Ok(outcome);
    }
    execute_new(host, request)
}

/// Decide, apply and record a request whose retry identity `prior_outcome`
/// found no receipt for, without reading the prior receipt again.
pub(crate) fn execute_new<Host>(
    host: &mut Host,
    request: Request,
) -> Result<Outcome, super::Failure>
where
    Host: RouteFencePort + DisablePort + RemovalPort + WithdrawalPort + super::ports::ReceiptPort,
{
    let decision = neural_stream_memory_ir_core::retention::decide(&request.facts)?;
    let application = apply(host, &request, decision)?;
    let receipt = super::evidence::build(super::evidence::Facts {
        request: &request,
        decision: application.decision,
        denial: application.denial,
        deletion_state: application.deletion_state,
        tombstone: application.tombstone,
        status: application.status,
        effects: application.effects,
        unobserved: application.unobserved,
        unresolved: application.unresolved,
        is_deletion_complete: application.is_deletion_complete,
        is_payload_deleted: application.is_payload_deleted,
        is_cache_evicted: application.is_cache_evicted,
        is_route_fenced: application.is_route_fenced,
        is_adapter_disabled: application.is_adapter_disabled,
        released_holds: application.released_holds,
    })?;
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.truth_verified);
    record(
        host,
        Unrecorded {
            idempotency_identity: request.idempotency_identity,
            receipt: Box::new(receipt),
        },
    )
}

/// Record the receipt that [`super::Failure::Unrecorded`] carried back,
/// without running its operation or any other adapter effect again.
///
/// When the retry identity already holds exactly this receipt, as after a
/// write that persisted before it failed, the receipt is replayed instead of
/// being recorded twice. When it holds any other receipt, whether another run
/// of the same request recorded it or another request did, nothing is
/// recorded and the receipt comes back in
/// [`super::Failure::ConflictingReceipt`]. When the receipt adapter fails
/// again, the receipt is carried back again.
pub fn record_unrecorded<Host>(
    host: &mut Host,
    unrecorded: Unrecorded,
) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    let Ok(prior) = host.prior_receipt(unrecorded.idempotency_identity) else {
        return Err(super::Failure::Unrecorded(unrecorded));
    };
    let Some(prior) = prior else {
        return record(host, unrecorded);
    };
    if prior != *unrecorded.receipt {
        return Err(super::Failure::ConflictingReceipt(unrecorded));
    }
    Ok(Outcome::Replay(unrecorded.receipt))
}

/// Persist one built receipt, or carry it back when the adapter fails.
fn record<Host>(host: &mut Host, unrecorded: Unrecorded) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    if host.record_receipt(&unrecorded.receipt).is_err() {
        return Err(super::Failure::Unrecorded(unrecorded));
    }
    Ok(Outcome::Observed(unrecorded.receipt))
}

/// The recorded outcome of an exact retry, `None` for a new request,
/// `ReceiptAdapter` when the receipt lookup fails, or `ConflictingRetry` when
/// the retry identity holds another request's receipt.
pub(crate) fn prior_outcome<Host>(
    host: &mut Host,
    request: &Request,
) -> Result<Option<Outcome>, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    let prior = host
        .prior_receipt(request.idempotency_identity)
        .map_err(|_failure| super::Failure::ReceiptAdapter)?;
    let Some(receipt) = prior else {
        return Ok(None);
    };
    if receipt.request_blake3 == super::evidence::identity_hex(request.request_identity) {
        return Ok(Some(Outcome::Replay(Box::new(receipt))));
    }
    Err(super::Failure::ConflictingRetry)
}

pub(super) fn apply<Host>(
    host: &mut Host,
    request: &Request,
    decision: neural_stream_memory_ir_core::retention::Decision,
) -> Result<Application, super::Failure>
where
    Host: RouteFencePort + DisablePort + RemovalPort + WithdrawalPort + super::ports::ReceiptPort,
{
    match decision {
        neural_stream_memory_ir_core::retention::Decision::Deny(denial) => Ok(blank(
            super::evidence::Status::Refused,
            "deny",
            Some(super::labels::denial_label(denial)),
            None,
        )),
        neural_stream_memory_ir_core::retention::Decision::Withdraw(plan) => {
            super::withdrawal::apply(host, request, &plan)
        }
        neural_stream_memory_ir_core::retention::Decision::Redact(plan) => Ok(projection(&plan)),
        neural_stream_memory_ir_core::retention::Decision::RemediationRequired(plan) => {
            super::gate::remediate(host, request, &plan)
        }
        neural_stream_memory_ir_core::retention::Decision::PurgePlan(plan) => {
            super::removal::remove(host, request, &plan)
        }
        neural_stream_memory_ir_core::retention::Decision::Retain => Ok(blank(
            super::evidence::Status::Retained,
            "retain",
            None,
            None,
        )),
    }
}

/// Build the non-effect plan result. No deletion is planned or observed.
pub(super) fn blank(
    status: super::evidence::Status,
    decision: &'static str,
    denial: Option<&'static str>,
    deletion_state: Option<&'static str>,
) -> Application {
    Application {
        status,
        decision,
        denial,
        deletion_state,
        tombstone: None,
        effects: Vec::new(),
        unobserved: Vec::new(),
        unresolved: Vec::new(),
        is_deletion_complete: false,
        is_payload_deleted: false,
        is_cache_evicted: false,
        is_route_fenced: false,
        is_adapter_disabled: false,
        released_holds: Vec::new(),
    }
}

fn projection(plan: &neural_stream_memory_ir_core::retention::ProjectionPlan) -> Application {
    debug_assert!(plan.information_loss);
    debug_assert!(plan.requires_admission);
    let mut application = blank(
        super::evidence::Status::RedactionRequired,
        "redact",
        None,
        Some("projected"),
    );
    application.effects.push(super::evidence::Effect {
        class: "artifact",
        subject: plan.artifact_id.as_str().to_string(),
        action: "project",
        adapter_identity: None,
        outcome: "required",
        is_observed: false,
    });
    application
        .unresolved
        .push("bounded-projection-requires-evidence-admission".to_string());
    application
}

#[cfg(test)]
mod tests {
    #[test]
    // Pin the receipt non-claims and false deletion flags for a retained artifact.
    fn retained_receipt_makes_no_deletion_or_legal_claim() -> Result<(), crate::retention::Failure>
    {
        let mut facts = crate::retention::test_support::facts();
        facts.current_time = Some(0);
        let mut host = crate::retention::test_support::Host::default();
        let outcome = super::execute(&mut host, crate::retention::test_support::request(facts))?;
        let super::Outcome::Observed(receipt) = outcome else {
            return Err(crate::retention::Failure::Fixture);
        };

        assert_eq!(
            (
                receipt.legal_compliance_claimed,
                receipt.deletion_complete,
                receipt.cache_evicted
            ),
            (false, false, false)
        );
        Ok(())
    }

    /// Run the fixture purge with its receipt write failing, and return the carried receipt
    /// with receipt writes working again and the lookup log cleared.
    fn unrecorded_purge(host: &mut crate::retention::test_support::Host) -> super::Unrecorded {
        host.record_failure = Some(crate::materialization::PortFailure::Unavailable);
        let result = super::execute(
            host,
            crate::retention::test_support::request(crate::retention::test_support::facts()),
        );
        let failure = crate::retention::test_support::expect_failure(
            result,
            "a failed receipt write must not report success",
        );
        let crate::retention::Failure::Unrecorded(unrecorded) = failure else {
            panic!("a failed receipt write must carry the receipt back, got {failure:?}");
        };
        host.record_failure = None;
        host.lookups.clear();
        unrecorded
    }

    #[test]
    // Pin that a receipt write failing after the removals carries back the complete receipt a
    // recorded run builds, so the removals keep their record.
    fn receipt_failure_carries_the_receipt_back_to_the_caller() {
        let mut control = crate::retention::test_support::Host::default();
        let Ok(super::Outcome::Observed(expected)) = super::execute(
            &mut control,
            crate::retention::test_support::request(crate::retention::test_support::facts()),
        ) else {
            panic!("the fixture purge must record a new receipt");
        };
        let mut host = crate::retention::test_support::Host {
            record_failure: Some(crate::materialization::PortFailure::Unavailable),
            ..Default::default()
        };

        let result = super::execute(
            &mut host,
            crate::retention::test_support::request(crate::retention::test_support::facts()),
        );
        let failure = crate::retention::test_support::expect_failure(
            result,
            "receipt failure must not report success",
        );
        assert_eq!(
            crate::retention::test_support::failure_name(&failure),
            "Unrecorded"
        );
        let crate::retention::Failure::Unrecorded(unrecorded) = failure else {
            unreachable!("the failure name is Unrecorded");
        };
        assert_eq!(expected.status, crate::retention::Status::PayloadPurged);
        assert_eq!(unrecorded.receipt(), expected.as_ref());
        assert_eq!(host.removal_calls, 6);
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin that the carried receipt is recorded under its own retry identity with no effect.
    fn record_unrecorded_records_the_carried_receipt_without_an_effect() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();

        let outcome = super::record_unrecorded(&mut host, unrecorded)
            .expect("the carried receipt must be recorded");

        assert_eq!(outcome, super::Outcome::Observed(Box::new(carried.clone())));
        assert_eq!(host.receipts, [carried]);
        assert_eq!(
            host.lookups,
            [crate::retention::test_support::identity(0xd1)]
        );
        assert_eq!(host.removal_calls, 6);
    }

    #[test]
    // Pin that a receipt write failing again carries the same receipt back again.
    fn record_unrecorded_carries_the_receipt_back_when_recording_fails_again() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();
        host.record_failure = Some(crate::materialization::PortFailure::Unavailable);

        let Err(crate::retention::Failure::Unrecorded(again)) =
            super::record_unrecorded(&mut host, unrecorded)
        else {
            panic!("a receipt that failed to record again must be carried back again");
        };

        assert_eq!(again.receipt(), &carried);
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin that a failed prior-receipt lookup carries the receipt back without writing it.
    fn record_unrecorded_carries_the_receipt_back_when_the_lookup_fails() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();
        host.prior_failure = Some(crate::materialization::PortFailure::Unavailable);

        let Err(crate::retention::Failure::Unrecorded(again)) =
            super::record_unrecorded(&mut host, unrecorded)
        else {
            panic!("a failed lookup must carry the receipt back");
        };

        assert_eq!(again.receipt(), &carried);
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin that a receipt an earlier failing write still persisted is replayed, not written twice.
    fn record_unrecorded_replays_a_receipt_an_earlier_write_persisted() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();
        host.prior = Some(carried.clone());

        let outcome = super::record_unrecorded(&mut host, unrecorded)
            .expect("a persisted receipt must be replayed");

        assert_eq!(outcome, super::Outcome::Replay(Box::new(carried)));
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin that another receipt of the same request, recorded by a second run before the
    // carried one, is never replayed in its place: the carried receipt comes back unrecorded.
    fn record_unrecorded_refuses_another_receipt_of_the_same_request() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();
        let mut other = carried.clone();
        other.status = crate::retention::Status::DeletionIncomplete;
        other.deletion_complete = false;
        other.payload_deleted = false;
        assert_eq!(other.request_blake3, carried.request_blake3);
        host.prior = Some(other);

        let result = super::record_unrecorded(&mut host, unrecorded);
        let failure =
            crate::retention::test_support::expect_failure(result, "a conflict must be refused");
        let crate::retention::Failure::ConflictingReceipt(handed) = failure else {
            panic!(
                "another receipt of the same request must hand the receipt back, got {failure:?}"
            );
        };
        assert_eq!(handed.receipt(), &carried);
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin that a receipt of another request under the same retry identity refuses the carried
    // receipt and hands it back unrecorded.
    fn record_unrecorded_refuses_a_receipt_of_another_request() {
        let mut host = crate::retention::test_support::Host::default();
        let unrecorded = unrecorded_purge(&mut host);
        let carried = unrecorded.receipt().clone();
        let mut other = carried.clone();
        other.request_blake3 =
            super::super::evidence::identity_hex(crate::retention::test_support::identity(0x77));
        host.prior = Some(other);

        let result = super::record_unrecorded(&mut host, unrecorded);
        let failure =
            crate::retention::test_support::expect_failure(result, "a conflict must be refused");
        assert_eq!(
            crate::retention::test_support::failure_name(&failure),
            "ConflictingReceipt"
        );
        let crate::retention::Failure::ConflictingReceipt(handed) = failure else {
            unreachable!("the failure name is ConflictingReceipt");
        };
        assert_eq!(handed.receipt(), &carried);
        assert!(host.receipts.is_empty());
    }

    #[test]
    // Pin projection as a required, unobserved effect rather than a completed replacement.
    fn projection_records_one_unobserved_artifact_effect() {
        let mut facts = crate::retention::test_support::facts();
        facts.sensitivity =
            neural_stream_memory_ir_core::retention::SensitivityClass::SecretDetected {
                detector: crate::retention::test_support::identity(0x32),
            };
        facts.policy.requires_redaction = true;
        let neural_stream_memory_ir_core::retention::Decision::Redact(plan) =
            neural_stream_memory_ir_core::retention::decide(&facts)
                .expect("valid secret-retention facts produce a projection")
        else {
            panic!("secret retention must require a projection");
        };

        let application = super::projection(&plan);
        assert_eq!(application.effects.len(), 1);
        assert_eq!(application.effects[0].class, "artifact");
        assert_eq!(application.effects[0].subject, plan.artifact_id.as_str());
        assert_eq!(application.effects[0].action, "project");
        assert_eq!(application.effects[0].outcome, "required");
        assert_eq!((application.effects[0].is_observed,), (false,));
    }
}
